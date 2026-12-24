// SPDX-License-Identifier: GPL-2.0-only

//! FERRIX virtio-net driver.
//!
//! Binds to a virtio network device (ID 1), reads its MAC address, registers
//! an Ethernet net_device, and uses NAPI for both RX and TX completion over
//! the virtqueues.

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

/// Allocation kept alive until the TX virtqueue returns its cookie.
struct TxPacket {
    buf: KVVec<u8>,
}

#[pin_data]
struct NetState {
    rx_vq: virtio::VirtQueue,
    tx_vq: virtio::VirtQueue,
    #[pin]
    tx_lock: SpinLock<()>,
    #[pin]
    rx: SpinLock<RxState>,
    rx_napi: *mut bindings::napi_struct,
    tx_napi: *mut bindings::napi_struct,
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

        // SAFETY: both NAPI contexts were added in probe and are valid while bound.
        unsafe {
            bindings::napi_enable(self.rx_napi);
            bindings::napi_enable(self.tx_napi);
        }

        self.rx_vq.kick();
        // Process any packets that arrived before NAPI was enabled.
        // SAFETY: `rx_napi` and `rx_vq` are valid.
        unsafe { bindings::netdev_napi_schedule(self.rx_napi, self.rx_vq.as_raw()) };
        Ok(())
    }

    fn stop(&self) {
        // SAFETY: both NAPI contexts were enabled in open().
        unsafe {
            bindings::napi_disable(self.tx_napi);
            bindings::napi_disable(self.rx_napi);
        }
    }

    fn remove_napi(&self) {
        self.rx_vq.disable_cb();
        self.tx_vq.disable_cb();
        // SAFETY: Called from unbind after the netdev is unregistered and
        // before the netdev is freed.
        unsafe {
            if !self.rx_napi.is_null() {
                bindings::netdev_napi_del(self.rx_napi);
                bindings::napi_free(self.rx_napi);
            }
            if !self.tx_napi.is_null() {
                bindings::netdev_napi_del(self.tx_napi);
                bindings::napi_free(self.tx_napi);
            }
        }
    }

    fn rx_interrupt(&self) {
        // SAFETY: `rx_napi` is valid until remove_napi().
        unsafe { bindings::netdev_napi_schedule(self.rx_napi, self.rx_vq.as_raw()) };
    }

    fn tx_interrupt(&self) {
        // SAFETY: `tx_napi` is valid until remove_napi().
        unsafe { bindings::netdev_napi_schedule(self.tx_napi, self.tx_vq.as_raw()) };
    }

    fn start_xmit(&self, skb: *mut bindings::sk_buff, dev: *mut bindings::net_device) -> bindings::netdev_tx_t {
        let len = unsafe { bindings::skb_len(skb) } as usize;
        if len == 0 || len + VIRTIO_NET_HDR_LEN > u16::MAX as usize {
            // SAFETY: The skb was handed to us by the network stack.
            unsafe { bindings::skb_free(skb) };
            return NETDEV_TX_OK;
        }

        let mut buf = match KVVec::<u8>::zeroed(len + VIRTIO_NET_HDR_LEN, GFP_ATOMIC) {
            Ok(buf) => buf,
            Err(_) => {
                unsafe { bindings::skb_free(skb) };
                return NETDEV_TX_OK;
            }
        };

        // SAFETY: `buf` has room after the virtio_net_hdr and `skb` is valid.
        let copied = unsafe {
            bindings::skb_copy_data(
                skb,
                buf.as_mut_slice()[VIRTIO_NET_HDR_LEN..].as_mut_ptr().cast(),
                len as u32,
            )
        };
        // SAFETY: The skb was handed to us by the network stack.
        unsafe { bindings::skb_free(skb) };
        if copied != 0 {
            return NETDEV_TX_OK;
        }

        let packet = match KBox::new(TxPacket { buf }, GFP_ATOMIC) {
            Ok(packet) => packet,
            Err(_) => return NETDEV_TX_OK,
        };
        let packet_raw = KBox::into_raw(packet);

        let result = {
            let _guard = self.tx_lock.lock();
            // SAFETY: `packet_raw` is owned by us until it is either freed
            // below or handed to the virtqueue as the completion cookie.
            let packet_ref = unsafe { &*packet_raw };
            let ret = self.tx_vq.add_outbuf_single_with_data(
                packet_ref.buf.as_slice(),
                packet_raw.cast(),
                GFP_ATOMIC,
            );
            if ret.is_ok() {
                let _ = self.tx_vq.kick();
            }
            ret
        };

        match result {
            Ok(()) => {
                // SAFETY: `dev` is valid and len fits.
                unsafe { bindings::netdev_tx_stats(dev, len as u32) };
                NETDEV_TX_OK
            }
            Err(_) => {
                // SAFETY: The virtqueue did not take ownership of the cookie.
                drop(unsafe { KBox::<TxPacket>::from_raw(packet_raw) });
                NETDEV_TX_OK
            }
        }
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

    fn poll_tx(&self, napi: *mut bindings::napi_struct, budget: usize) -> usize {
        let max_packets = core::cmp::min(budget, 64);
        let mut done = 0usize;

        for _ in 0..max_packets {
            let mut len = 0u32;
            let ptr = self.tx_vq.get_buf(&mut len);
            if ptr.is_null() {
                break;
            }
            // SAFETY: `ptr` is the cookie passed to add_outbuf_single_with_data.
            drop(unsafe { KBox::<TxPacket>::from_raw(ptr.cast::<TxPacket>()) });
            done += 1;
        }

        if done > 0 && !self.netdev.is_null() {
            // SAFETY: `netdev` is valid; wake any stopped TX queue.
            unsafe { bindings::netdev_wake_queue(self.netdev) };
        }

        if done < budget {
            // SAFETY: `napi` and the TX virtqueue are valid.
            unsafe {
                bindings::netdev_napi_complete(napi, self.tx_vq.as_raw(), done as c_int);
            }
        }
        done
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

unsafe fn state_from_vq<'a>(vq: *mut bindings::virtqueue) -> Option<&'a NetState> {
    // SAFETY: `vq` belongs to this virtio device; drvdata is our
    // `FerrixVirtioNet` once probe has completed.
    let data_ptr =
        unsafe { bindings::virtio_get_drvdata(vq) } as *const FerrixVirtioNet;
    if data_ptr.is_null() {
        return None;
    }
    // SAFETY: The driver data lives while the virtio device is bound.
    let data = unsafe { &*data_ptr };
    Some(&**data.state_holder)
}

unsafe extern "C" fn rx_vq_callback(vq: *mut bindings::virtqueue) {
    // SAFETY: The callback is only invoked for our RX queue.
    if let Some(state) = unsafe { state_from_vq(vq) } {
        state.rx_interrupt();
    }
}

unsafe extern "C" fn tx_vq_callback(vq: *mut bindings::virtqueue) {
    // SAFETY: The callback is only invoked for our TX queue.
    if let Some(state) = unsafe { state_from_vq(vq) } {
        state.tx_interrupt();
    }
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

unsafe extern "C" fn napi_poll_tx(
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
    state.poll_tx(napi, budget) as c_int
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
    let Some(state) = (unsafe { state_from_dev(dev) }) else {
        // SAFETY: The skb was handed to us by the network stack.
        unsafe { bindings::skb_free(skb) };
        return NETDEV_TX_OK;
    };
    state.start_xmit(skb, dev)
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

        let (rx_vq, tx_vq) = dev.find_two_vqs(
            c"rx",
            c"tx",
            Some(rx_vq_callback),
            Some(tx_vq_callback),
        )?;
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

        // SAFETY: Both allocate zeroed NAPI contexts. They are freed on probe
        // failure or in unbind after netif_napi_del().
        let rx_napi = unsafe { bindings::napi_alloc() };
        if rx_napi.is_null() {
            return Err(ENOMEM);
        }
        let rx_napi_guard = ScopeGuard::new_with_data(rx_napi, |napi| unsafe {
            bindings::napi_free(napi);
        });

        let tx_napi = unsafe { bindings::napi_alloc() };
        if tx_napi.is_null() {
            return Err(ENOMEM);
        }
        let tx_napi_guard = ScopeGuard::new_with_data(tx_napi, |napi| unsafe {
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
                rx_napi,
                tx_napi,
                netdev: netdev_ptr,
            }),
            GFP_KERNEL,
        )?;

        let state_holder = KBox::new(state.clone(), GFP_KERNEL)?;
        let holder_ptr: *const Arc<NetState> = &*state_holder;
        netdev.set_priv_ptr(holder_ptr);

        // SAFETY: `netdev_ptr` is valid; both NAPI contexts are allocated and
        // their callbacks only use state accessible via netdev_priv.
        unsafe {
            bindings::netdev_napi_add(netdev_ptr, rx_napi, Some(napi_poll));
            bindings::netdev_napi_add(netdev_ptr, tx_napi, Some(napi_poll_tx));
        }

        // From here on the NAPI contexts own the cleanup path on failure.
        let rx_napi = rx_napi_guard.dismiss();
        let tx_napi = tx_napi_guard.dismiss();
        let napi_guard = ScopeGuard::new_with_data((rx_napi, tx_napi), |(rx, tx)| unsafe {
            bindings::netdev_napi_del(rx);
            bindings::napi_free(rx);
            bindings::netdev_napi_del(tx);
            bindings::napi_free(tx);
        });

        netdev.register()?;

        // Registration succeeded; keep the NAPI contexts alive.
        napi_guard.dismiss();

        *netdev_slot.lock().as_mut().get_mut() = Some(netdev);
        pr_info!("FERRIX virtio-net: registered net_device with RX/TX NAPI\n");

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
