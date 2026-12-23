// SPDX-License-Identifier: GPL-2.0-only

//! Minimal FERRIX virtio-console driver.
//!
//! Binds to the virtio console device (ID 3), creates the port 0 input/output
//! virtqueues, marks the device ready, and sends a short greeting on the
//! output queue. The full hvc/tty console integration is intentionally left
//! to the C driver for now; this validates the Rust virtqueue data path.

use kernel::{
    bindings,
    device,
    device_id::IdArray,
    driver,
    prelude::*,
    virtio, //
    InPlaceModule,
};

const VIRTIO_ID_CONSOLE: u32 = 3;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_CONSOLE, VIRTIO_DEV_ANY_ID),
]);

static HELLO: &[u8] = b"FERRIX virtio-console: hello from Rust\n";

struct FerrixVirtioConsole {
    _hello: KVVec<u8>,
    _rx: KVVec<u8>,
}

unsafe extern "C" fn input_callback(vq: *mut bindings::virtqueue) {
    let mut len: u32 = 0;
    // SAFETY: `vq` is the queue passed by the virtio core to the callback.
    let data = unsafe { bindings::virtqueue_get_buf(vq, &mut len) };

    if data.is_null() {
        return;
    }

    // SAFETY: `data` was registered with an input buffer of at least `len` bytes and is owned
    // by this driver's receive buffer.
    let bytes = unsafe { core::slice::from_raw_parts(data.cast::<u8>(), len as usize) };

    if let Ok(text) = core::str::from_utf8(bytes) {
        pr_info!(
            "FERRIX virtio-console: received {:?} ({} bytes)\n",
            text,
            len
        );
    } else {
        pr_info!("FERRIX virtio-console: received {} bytes\n", len);
    }
}

impl virtio::Driver for FerrixVirtioConsole {
    type Data<'bound> = Self;

    const ID_TABLE: virtio::IdTable = &VIRTIO_ID_TABLE;

    fn probe<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
    ) -> impl PinInit<Self, Error> + 'bound {
        let id = dev.id();
        pr_info!(
            "FERRIX virtio-console: probing device={} vendor={:#x}\n",
            id.device,
            id.vendor
        );

        let (in_vq, out_vq) =
            dev.find_two_vqs(c"input", c"output", Some(input_callback), None)?;
        pr_info!(
            "FERRIX virtio-console: queues ready input={} output={}\n",
            in_vq.size(),
            out_vq.size()
        );
        dev.device_ready();

        // Use kmalloc-backed buffers (DMA-visible on arm64, unlike static .rodata).
        let mut hello = KVVec::new();
        hello.extend_from_slice(HELLO, GFP_KERNEL)?;
        out_vq.add_outbuf_single(hello.as_slice(), GFP_KERNEL)?;
        let kicked = out_vq.kick();
        pr_info!("FERRIX virtio-console: hello sent (kick={})\n", kicked);

        let mut rx = KVVec::new();
        rx.extend_from_slice(&[0u8; 64], GFP_KERNEL)?;
        in_vq.add_inbuf_single(rx.as_mut_slice(), GFP_KERNEL)?;
        in_vq.kick();
        pr_info!("FERRIX virtio-console: input buffer posted\n");

        Ok(Self { _hello: hello, _rx: rx })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        _this: Pin<&'bound Self::Data<'bound>>,
    ) {
        dev.del_vqs();
        pr_info!("FERRIX virtio-console: removed\n");
    }
}

#[pin_data]
struct FerrixVirtioConsoleModule {
    #[pin]
    _driver: driver::Registration<virtio::Adapter<FerrixVirtioConsole>>,
}

impl InPlaceModule for FerrixVirtioConsoleModule {
    fn init(module: &'static ThisModule) -> impl PinInit<Self, Error> {
        try_pin_init!(Self {
            _driver <- driver::Registration::new(c"ferrix_virtio_console", module),
        })
    }
}

module! {
    type: FerrixVirtioConsoleModule,
    name: "ferrix_virtio_console",
    authors: ["The FERRIX Authors"],
    description: "FERRIX virtio-console driver",
    license: "GPL",
}
