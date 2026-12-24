// SPDX-License-Identifier: GPL-2.0-only

//! FERRIX virtio-net driver.
//!
//! Binds to a virtio network device (ID 1), reads its MAC address, registers
//! an Ethernet net_device, and uses NAPI with the RX/TX virtqueues for
//! packet I/O.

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
    types::ScopeGuard,
    virtio, //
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
    started: bool,
    buf: Option<KVec<u8>>,
}

#[pin_data]
struct NetState {
    rx_vq: virtio::VirtQueue,
    tx_vq: virtio::VirtQueue,
    #[pin]
    tx_lock: SpinLock<()>,
    #[pin]
    rx: SpinLock<RxState>,
    napi: *mut bindings::napi_struct,
    netdev: *mut bindings::net_device,
}

// SAFETY: `NetState` is owned by the virtio driver data; the raw NAPI and
// netdev pointers remain valid until unbind removes NAPI and unregisters the
// netdev. Virtqueue operations synchronize internally.
unsafe impl Send for NetState {}
unsafe impl Sync for NetState {}

impl NetState {
    fn prepare_rx(&self) -> Result {
        // Allocate before taking the spinlock (GFP_KERNEL can sleep).
        // KVec keeps the RX buffer physically contiguous for DMA mapping.
        let mut buf = KVec::<u8>::zeroed(RX_SLOTS * RX_SLOT_SIZE, GFP_KERNEL)?;

        let mut rx = self.rx.lock();
        if rx.started {
            return Ok(());
        }

        for i in 0..RX_SLOTS {
            let start = i * RX_SLOT_SIZE;
            let end = start + RX_SLOT_SIZE;
            let slot = &mut buf.as_mut_slice()[start..end];
            // GFP_ATOMIC: we hold the RX spinlock. The ring has 256 entries,
            // so adding 32 in-buffers needs no allocation.
            self.rx_vq.add_inbuf_single(slot, GFP_ATOMIC)?;
        }

        rx.buf = Some(buf);
        rx.started = true;
        Ok(())
    }

    fn open(&self) -> Result {
        self.prepare_rx()?;

        // SAFETY: `napi` was added in probe and is valid while bound.
        unsafe { bindings::napi_enable(self.napi) };

        self.rx_vq.kick();
        // Process any packets that arrived before NAPI was enabled.
        // SAFETY: `napi` and `rx_vq` are valid.
        unsafe { bindings::netdev_napi_schedule(self.napi, self.rx_vq.as_raw()) };
        Ok(())
    }

    fn stop(&self) {
        // SAFETY: `napi` was enabled in open().
        unsafe { bindings::napi_disable(self.napi) };
    }

    fn remove_napi(&self) {
        if self.napi.is_null() {
            return;
        }
        self.rx_vq.disable_cb();
        // SAFETY: Called from unbind after the netdev is unregistered and
        // before the netdev is freed.
        unsafe {
            bindings::netdev_napi_del(self.napi);
            bindings::napi_free(self.napi);
        }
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

    fn rx_interrupt(&self) {
        // SAFETY: `napi` is valid until remove_napi().
        unsafe { bindings::netdev_napi_schedule(self.napi, self.rx_vq.as_raw()) };
    }

    fn poll_rx(&self, napi: *mut bindings::napi_struct, budget: usize) -> usize {
        let max_packets = core::cmp::min(budget, RX_SLOTS);
        let mut processed = 0usize;
        let mut did_kick = false;
        let mut frame_buf = [0u8; RX_SLOT_SIZE];

        for _ in 0..max_packets {
            let mut frame_len = 0usize;

            {
                let mut rx = self.rx.lock();
                let Some(buf) = rx.buf.as_mut() else {
                    break;
                };

                let mut len = 0u32;
                let ptr = self.rx_vq.get_buf(&mut len);
                if ptr.is_null() {
                    break;
                }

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

                // SAFETY: `off` is in bounds and `RX_SLOT_SIZE` bytes fit.
                let slot_ptr = unsafe { buf.as_mut_ptr().add(off) };
                let total = core::cmp::min(len as usize, RX_SLOT_SIZE);
                let payload_len = total.saturating_sub(VIRTIO_NET_HDR_LEN);
                if payload_len > 0 {
                    // SAFETY: The payload lies in the slot; copy it out before
                    // dropping the spinlock and handing it to NAPI.
                    let src = unsafe {
                        core::slice::from_raw_parts(
                            slot_ptr.add(VIRTIO_NET_HDR_LEN),
                            payload_len,
                        )
                    };
                    frame_buf[..payload_len].copy_from_slice(src);
                    frame_len = payload_len;
                }

                // SAFETY: The completed buffer is the whole slot; re-arm it.
                let slot = unsafe { core::slice::from_raw_parts_mut(slot_ptr, RX_SLOT_SIZE) };
                if self.rx_vq.add_inbuf_single(slot, GFP_ATOMIC).is_err() {
                    break;
                }
                did_kick = true;
            }

            if frame_len > 0 && !self.netdev.is_null() {
                // SAFETY: `napi` and `netdev` are valid; `frame_buf` is readable.
                unsafe {
                    bindings::netdev_napi_rx_frame(
                        napi,
                        self.netdev,
                        frame_buf.as_ptr(),
                        frame_len as u32,
                    );
                }
                processed += 1;
            }
        }

        if did_kick {
            self.rx_vq.kick();
        }
        processed
    }
}

/// Borrow the `NetState` stored in a net_device's private area.
///
/// # Safety
///
/// `dev` must be a live net_device registered by this driver. The returned
/// reference is valid for as long as the driver data and net_device are live.
unsafe fn state_from_dev<'a>(dev: *mut bindings::net_device) -> Option<&'a NetState> {
    // SAFETY: The caller guarantees `dev` was registered by this driver with a
    // pointer to an `Arc<NetState>` stored in its private area.
    let holder = unsafe { NetDevice::priv_ptr::<Arc<NetState>>(dev) };
    if holder.is_null() {
        return None;
    }
    // SAFETY: `holder` points to an initialized `Arc<NetState>` owned by the
    // driver data and valid for the duration of the net_device lifetime.
    Some(unsafe { &**holder })
}

/// The struct is stored as virtio driver data; this is the concrete type.
struct FerrixVirtioNet {
    netdev: Arc<Mutex<Option<NetDevice>>>,
    state_holder: KBox<Arc<NetState>>,
}

unsafe extern "C" fn rx_vq_callback(vq: *mut bindings::virtqueue) {
    // SAFETY: `vq` belongs to this virtio device; drvdata is our
    // `FerrixVirtioNet` once probe has completed.
    let data_ptr =
        unsafe { bindings::virtio_get_drvdata(vq) } as *const FerrixVirtioNet;
    if data_ptr.is_null() {
        return;
    }

    // SAFETY: The driver data lives while the virtio device is bound.
    let data = unsafe { &*data_ptr };
    let state: &NetState = &**data.state_holder;
    state.rx_interrupt();
}

unsafe extern "C" fn napi_poll(
    napi: *mut bindings::napi_struct,
    budget: c_int,
) -> c_int {
    // SAFETY: The network stack passes a valid napi_struct.
    let dev = unsafe { bindings::napi_get_dev(napi) };
    if dev.is_null() {
        return 0;
    }

    // SAFETY: `dev` is the net_device registered by this driver.
    let Some(state) = (unsafe { state_from_dev(dev) }) else {
        return 0;
    };

    let budget = if budget > 0 { budget as usize } else { 0 };
    let work = state.poll_rx(napi, budget);

    if work < budget {
        // SAFETY: `napi` and the RX virtqueue are valid.
        unsafe {
            bindings::netdev_napi_complete(napi, state.rx_vq.as_raw(), work as c_int);
        }
    }

    work as c_int
}

unsafe extern "C" fn ndo_open(dev: *mut bindings::net_device) -> c_int {
    // SAFETY: The network stack passes a valid registered net_device.
    let Some(state) = (unsafe { state_from_dev(dev) }) else {
        return ENODEV.to_errno();
    };

    if let Err(e) = state.open() {
        return e.to_errno();
    }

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

        let (rx_vq, tx_vq) =
            dev.find_two_vqs(c"rx", c"tx", Some(rx_vq_callback), None)?;
        pr_info!(
            "FERRIX virtio-net: queues ready rx={} tx={}\n",
            rx_vq.size(),
            tx_vq.size()
        );
        dev.device_ready();

        let netdev_slot: Arc<Mutex<Option<NetDevice>>> =
            Arc::pin_init(new_mutex!(None), GFP_KERNEL)?;

        let mut netdev =
            NetDevice::alloc_etherdev(core::mem::size_of::<*const core::ffi::c_void>())?;
        netdev.set_ops(&NET_OPS);
        netdev.set_mac(&mac);
        let netdev_ptr = netdev.as_raw();

        // SAFETY: Allocates a zeroed NAPI context; freed on probe failure or
        // in unbind after netif_napi_del().
        let napi = unsafe { bindings::napi_alloc() };
        if napi.is_null() {
            return Err(ENOMEM);
        }
        let napi_guard = ScopeGuard::new_with_data(napi, |napi| unsafe {
            bindings::napi_free(napi);
        });

        let state = Arc::pin_init(
            try_pin_init!(NetState {
                rx_vq,
                tx_vq,
                tx_lock <- new_spinlock!(()),
                rx <- new_spinlock!(RxState {
                    started: false,
                    buf: None,
                }),
                napi,
                netdev: netdev_ptr,
            }),
            GFP_KERNEL,
        )?;

        let state_holder = KBox::new(state.clone(), GFP_KERNEL)?;
        let holder_ptr: *const Arc<NetState> = &*state_holder;
        netdev.set_priv_ptr(holder_ptr);

        // SAFETY: `netdev_ptr` is valid; `napi` was allocated above and the
        // poll callback only uses state accessible via netdev_priv.
        unsafe {
            bindings::netdev_napi_add(netdev_ptr, napi, Some(napi_poll));
        }

        // From here on the NAPI context owns the cleanup path on failure.
        let napi = napi_guard.dismiss();
        let napi_guard = ScopeGuard::new_with_data(napi, |napi| unsafe {
            bindings::netdev_napi_del(napi);
            bindings::napi_free(napi);
        });

        netdev.register()?;

        // Registration succeeded; keep the NAPI context alive.
        napi_guard.dismiss();

        *netdev_slot.lock().as_mut().get_mut() = Some(netdev);
        pr_info!("FERRIX virtio-net: registered net_device with NAPI\n");

        Ok(Self {
            netdev: netdev_slot,
            state_holder,
        })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        this: Pin<&'bound Self::Data<'bound>>,
    ) {
        let state: &NetState = &**this.state_holder;

        // Unregister the netdev first (calls ndo_stop if it was up).
        {
            let mut guard = this.netdev.lock();
            if let Some(netdev) = guard.as_mut().get_mut() {
                netdev.unregister();
            }
        }

        // NAPI can now be deleted while the netdev is still allocated.
        state.remove_napi();

        let netdev = {
            let mut guard = this.netdev.lock();
            guard.as_mut().get_mut().take()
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
