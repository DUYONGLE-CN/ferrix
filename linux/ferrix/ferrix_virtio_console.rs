// SPDX-License-Identifier: GPL-2.0-only

//! Minimal FERRIX virtio-console driver.
//!
//! Binds to the virtio console device (ID 3), creates the port 0 input/output
//! virtqueues, marks the device ready, and sends a short greeting on the
//! output queue. The full hvc/tty console integration is intentionally left
//! to the C driver for now; this validates the Rust virtqueue data path.

use kernel::{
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

        let (in_vq, out_vq) = dev.find_two_vqs(c"input", c"output", None, None)?;
        pr_info!(
            "FERRIX virtio-console: queues ready input={} output={}\n",
            in_vq.size(),
            out_vq.size()
        );
        dev.device_ready();

        // Use a kmalloc-backed buffer (DMA-visible on arm64, unlike static .rodata).
        let mut hello = KVVec::new();
        hello.extend_from_slice(HELLO, GFP_KERNEL)?;
        out_vq.add_outbuf_single(hello.as_slice(), GFP_KERNEL)?;
        let kicked = out_vq.kick();
        pr_info!("FERRIX virtio-console: hello sent (kick={})\n", kicked);

        Ok(Self { _hello: hello })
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
