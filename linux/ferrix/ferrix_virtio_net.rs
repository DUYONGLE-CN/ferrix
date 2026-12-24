// SPDX-License-Identifier: GPL-2.0-only

//! FERRIX virtio-net driver.
//!
//! Binds to a virtio network device (ID 1), reads its MAC address, registers
//! an Ethernet net_device, and uses the RX/TX virtqueues for packet I/O.
//! RX is polled from a delayed work item until NAPI/interrupt integration is
//! added.

use kernel::{
    bindings,
    device,
    device_id::IdArray,
    driver,
    net::dev::Device as NetDevice,
    new_mutex,
    new_spinlock,
    prelude::*,
    sync::{
        Arc,
        Mutex,
        SpinLock, //
    },
    time::msecs_to_jiffies,
    virtio,
    workqueue::{
        self,
        impl_has_delayed_work,
        new_delayed_work,
        DelayedWork,
        WorkItem, //
    },
    InPlaceModule,
};

const VIRTIO_ID_NET: u32 = 1;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;
const VIRTIO_NET_HDR_LEN: usize = 12;

const RX_SLOTS: usize = 32;
const RX_SLOT_SIZE: usize = 2048;

const NETDEV_TX_OK: bindings::netdev_tx_t = 0;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_NET, VIRTIO_DEV_ANY_ID),
]);

struct RxState {
    running: bool,
    started: bool,
    buf: Option<KVVec<u8>>,
}

#[pin_data]
struct NetState {
    rx_vq: virtio::VirtQueue,
    tx_vq: virtio::VirtQueue,
    #[pin]
    tx_lock: SpinLock<()>,
    #[pin]
    rx: Mutex<RxState>,
    #[pin]
    work: DelayedWork<NetState>,
    netdev: *mut bindings::net_device,
}

impl_has_delayed_work! {
    impl HasDelayedWork<Self> for NetState { self.work }
}

// SAFETY: `NetState` is owned by the virtio driver data; the raw netdev
// pointer remains valid until unbind unregisters the netdev after canceling
// the RX work. Virtqueue operations synchronize internally.
unsafe impl Send for NetState {}
unsafe impl Sync for NetState {}

impl NetState {
    fn prepare_rx_locked(&self, rx: &mut RxState) -> Result {
        if rx.started {
            return Ok(());
        }

        let mut buf = KVVec::<u8>::zeroed(RX_SLOTS * RX_SLOT_SIZE, GFP_KERNEL)?;
        for i in 0..RX_SLOTS {
            let start = i * RX_SLOT_SIZE;
            let end = start + RX_SLOT_SIZE;
            let slot = &mut buf.as_mut_slice()[start..end];
            self.rx_vq.add_inbuf_single(slot, GFP_KERNEL)?;
        }
        self.rx_vq.kick();

        rx.buf = Some(buf);
        rx.started = true;
        Ok(())
    }

    fn open(&self) -> Result {
        let mut rx = self.rx.lock();
        rx.running = true;
        if let Err(e) = self.prepare_rx_locked(&mut rx) {
            rx.running = false;
            return Err(e);
        }
        Ok(())
    }

    fn stop(&self) {
        self.rx.lock().running = false;
    }

    fn shutdown(&self) {
        self.rx.lock().running = false;
        self.work.cancel_sync();
    }

    fn start_polling(self: &Arc<Self>) {
        let _ = workqueue::system_dfl().enqueue_delayed(self.clone(), msecs_to_jiffies(5));
    }

    fn send_frame(&self, frame: &[u8]) -> Result {
        let _guard = self.tx_lock.lock();

        let mut tx = KVVec::<u8>::new();
        tx.extend_from_slice(&[0u8; VIRTIO_NET_HDR_LEN], GFP_ATOMIC)?;
        tx.extend_from_slice(frame, GFP_ATOMIC)?;

        self.tx_vq.add_outbuf_single(tx.as_slice(), GFP_ATOMIC)?;
        self.tx_vq.kick();

        let mut len = 0u32;
        for _ in 0..10_000_000 {
            let ptr = self.tx_vq.get_buf(&mut len);
            if !ptr.is_null() {
                return Ok(());
            }
            core::hint::spin_loop();
        }
        Err(ETIMEDOUT)
    }

    fn poll_rx_locked(state: &Self, rx: &mut RxState) -> bool {
        let mut did_work = false;

        for _ in 0..RX_SLOTS {
            let mut len = 0u32;
            let ptr = state.rx_vq.get_buf(&mut len);
            if ptr.is_null() {
                break;
            }
            did_work = true;

            let Some(buf) = rx.buf.as_mut() else {
                break;
            };

            let base = buf.as_mut_ptr() as usize;
            let addr = ptr as usize;
            if addr < base {
                continue;
            }
            let off = addr - base;
            let buf_len = buf.len();
            if off + RX_SLOT_SIZE > buf_len || off % RX_SLOT_SIZE != 0 {
                continue;
            }

            // SAFETY: `off` is in bounds of `buf` and `RX_SLOT_SIZE` bytes fit.
            let slot_ptr = unsafe { buf.as_mut_ptr().add(off) };
            let total = core::cmp::min(len as usize, RX_SLOT_SIZE);
            let frame_len = total.saturating_sub(VIRTIO_NET_HDR_LEN);
            if frame_len > 0 && !state.netdev.is_null() {
                // SAFETY: The frame lies within the slot and `netdev` is valid
                // while the device is registered.
                unsafe {
                    bindings::netdev_rx_frame(
                        state.netdev,
                        slot_ptr.add(VIRTIO_NET_HDR_LEN),
                        frame_len as u32,
                    );
                }
            }

            // SAFETY: The completed buffer is the whole slot; re-arm it.
            let slot = unsafe { core::slice::from_raw_parts_mut(slot_ptr, RX_SLOT_SIZE) };
            if state.rx_vq.add_inbuf_single(slot, GFP_KERNEL).is_err() {
                break;
            }
        }

        if did_work {
            state.rx_vq.kick();
        }
        did_work
    }
}

impl WorkItem for NetState {
    type Pointer = Arc<NetState>;

    fn run(this: Arc<Self>) {
        let mut rx = this.rx.lock();
        if !rx.running {
            return;
        }

        Self::poll_rx_locked(&this, &mut rx);

        if rx.running {
            let _ =
                workqueue::system_dfl().enqueue_delayed(this.clone(), msecs_to_jiffies(10));
        }
    }
}

/// Clone the `Arc<NetState>` stored in a net_device's private area.
///
/// # Safety
///
/// `dev` must be a live net_device registered by this driver.
unsafe fn state_from_dev(dev: *mut bindings::net_device) -> Option<Arc<NetState>> {
    // SAFETY: The caller guarantees `dev` was registered by this driver with a
    // pointer to an `Arc<NetState>` stored in its private area.
    let holder = unsafe { NetDevice::priv_ptr::<Arc<NetState>>(dev) };
    if holder.is_null() {
        return None;
    }
    // SAFETY: `holder` points to an initialized `Arc<NetState>` owned by the
    // driver data and valid for the duration of the net_device lifetime.
    Some(unsafe { (*holder).clone() })
}

unsafe extern "C" fn ndo_open(dev: *mut bindings::net_device) -> c_int {
    // SAFETY: The network stack passes a valid registered net_device.
    let Some(state) = (unsafe { state_from_dev(dev) }) else {
        return ENODEV.to_errno();
    };

    if let Err(e) = state.open() {
        return e.to_errno();
    }

    state.start_polling();
    // SAFETY: `dev` is a valid net_device.
    unsafe {
        bindings::netdev_carrier_on(dev);
        bindings::netdev_start_queue(dev);
    }
    0
}

unsafe extern "C" fn ndo_stop(dev: *mut bindings::net_device) -> c_int {
    // SAFETY: The network stack passes a valid registered net_device.
    if let Some(state) = unsafe { state_from_dev(dev) } {
        state.stop();
    }
    // SAFETY: `dev` is a valid net_device.
    unsafe {
        bindings::netdev_carrier_off(dev);
        bindings::netdev_stop_queue(dev);
    }
    0
}

unsafe extern "C" fn ndo_start_xmit(
    skb: *mut bindings::sk_buff,
    dev: *mut bindings::net_device,
) -> bindings::netdev_tx_t {
    // SAFETY: The network stack passes a valid skb and net_device.
    let state = unsafe { state_from_dev(dev) };
    let len = unsafe { bindings::skb_len(skb) } as usize;

    if let Some(state) = state {
        if len > 0 && len <= u16::MAX as usize {
            if let Ok(mut frame) = KVVec::<u8>::zeroed(len, GFP_ATOMIC) {
                // SAFETY: `frame` is writable for `len` bytes and `skb` is valid.
                let copied = unsafe {
                    bindings::skb_copy_data(
                        skb,
                        frame.as_mut_slice().as_mut_ptr().cast(),
                        len as u32,
                    )
                };
                if copied == 0 && state.send_frame(frame.as_slice()).is_ok() {
                    // SAFETY: `dev` is valid and len fits.
                    unsafe { bindings::netdev_tx_stats(dev, len as u32) };
                }
            }
        }
    }

    // SAFETY: The skb was handed to us by the network stack and is consumed.
    unsafe { bindings::skb_free(skb) };
    NETDEV_TX_OK
}

// SAFETY: The callbacks follow the net_device_ops signatures and only touch
// net_devices registered by this driver.
static NET_OPS: bindings::net_device_ops = unsafe {
    let mut ops: bindings::net_device_ops = core::mem::zeroed();
    ops.ndo_open = Some(ndo_open);
    ops.ndo_stop = Some(ndo_stop);
    ops.ndo_start_xmit = Some(ndo_start_xmit);
    ops
};

struct FerrixVirtioNet {
    netdev: Arc<Mutex<Option<NetDevice>>>,
    state_holder: KBox<Arc<NetState>>,
}

impl virtio::Driver for FerrixVirtioNet {
    type Data<'bound> = Self;

    const ID_TABLE: virtio::IdTable = &VIRTIO_ID_TABLE;

    fn probe<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
    ) -> impl PinInit<Self, Error> + 'bound {
        let id = dev.id();
        pr_info!(
            "FERRIX virtio-net: probing device={} vendor={:#x}\n",
            id.device,
            id.vendor
        );

        let mut cfg = [0u8; 12];
        dev.config_get(0, &mut cfg);
        let mac = [cfg[0], cfg[1], cfg[2], cfg[3], cfg[4], cfg[5]];
        pr_info!(
            "FERRIX virtio-net: mac={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}\n",
            mac[0],
            mac[1],
            mac[2],
            mac[3],
            mac[4],
            mac[5]
        );

        let (rx_vq, tx_vq) = dev.find_two_vqs(c"rx", c"tx", None, None)?;
        pr_info!(
            "FERRIX virtio-net: queues ready rx={} tx={}\n",
            rx_vq.size(),
            tx_vq.size()
        );
        dev.device_ready();

        let mut netdev =
            NetDevice::alloc_etherdev(core::mem::size_of::<*const core::ffi::c_void>())?;
        netdev.set_ops(&NET_OPS);
        netdev.set_mac(&mac);
        let netdev_ptr = netdev.as_raw();

        let state = Arc::pin_init(
            try_pin_init!(NetState {
                rx_vq,
                tx_vq,
                tx_lock <- new_spinlock!(()),
                rx <- new_mutex!(RxState {
                    running: false,
                    started: false,
                    buf: None,
                }),
                work <- new_delayed_work!("ferrix_virtio_net_rx"),
                netdev: netdev_ptr,
            }),
            GFP_KERNEL,
        )?;

        let state_holder = KBox::new(state.clone(), GFP_KERNEL)?;
        let holder_ptr: *const Arc<NetState> = &*state_holder;
        netdev.set_priv_ptr(holder_ptr);

        netdev.register()?;
        pr_info!("FERRIX virtio-net: registered net_device\n");

        let netdev = Arc::pin_init(new_mutex!(Some(netdev)), GFP_KERNEL)?;

        Ok(Self {
            netdev,
            state_holder,
        })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        this: Pin<&'bound Self::Data<'bound>>,
    ) {
        // Stop RX polling and wait for any running work before unregistering.
        let state = (&*this.state_holder).clone();
        state.shutdown();

        let netdev = {
            let mut guard = this.netdev.lock();
            guard.take()
        };
        drop(netdev);

        dev.del_vqs();
        pr_info!("FERRIX virtio-net: removed\n");
    }
}

#[pin_data]
struct FerrixVirtioNetModule {
    #[pin]
    _driver: driver::Registration<virtio::Adapter<FerrixVirtioNet>>,
}

impl InPlaceModule for FerrixVirtioNetModule {
    fn init(module: &'static ThisModule) -> impl PinInit<Self, Error> {
        try_pin_init!(Self {
            _driver <- driver::Registration::new(c"ferrix_virtio_net", module),
        })
    }
}

module! {
    type: FerrixVirtioNetModule,
    name: "ferrix_virtio_net",
    authors: ["The FERRIX Authors"],
    description: "FERRIX virtio-net driver",
    license: "GPL",
}
