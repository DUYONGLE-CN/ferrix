// SPDX-License-Identifier: GPL-2.0-only

//! Minimal FERRIX virtio probe driver.
//!
//! Binds to `virtio-rng` devices (ID 4) and logs probe/remove to validate the
//! `rust/kernel` virtio abstractions without claiming a device that the C
//! drivers in this configuration own (`CONFIG_HW_RANDOM_VIRTIO` is disabled).

use kernel::{
    device,
    device_id::IdArray,
    driver,
    prelude::*,
    virtio, //
    InPlaceModule,
};

const VIRTIO_ID_RNG: u32 = 4;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_RNG, VIRTIO_DEV_ANY_ID),
]);

struct FerrixVirtioProbe;

impl virtio::Driver for FerrixVirtioProbe {
    type Data<'bound> = Self;

    const ID_TABLE: virtio::IdTable = &VIRTIO_ID_TABLE;

    fn probe<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
    ) -> impl PinInit<Self, Error> + 'bound {
        let id = dev.id();
        pr_info!(
            "FERRIX virtio probe: device={} vendor={:#x}\n",
            id.device,
            id.vendor
        );

        let vq = dev.find_one_vq(c"ferrix-probe", None)?;
        pr_info!("FERRIX virtio probe: queue size={}\n", vq.size());
        dev.device_ready();

        Ok(Self)
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        _this: Pin<&'bound Self::Data<'bound>>,
    ) {
        dev.del_vqs();
        pr_info!("FERRIX virtio probe: removed\n");
    }
}

#[pin_data]
struct FerrixVirtioModule {
    #[pin]
    _driver: driver::Registration<virtio::Adapter<FerrixVirtioProbe>>,
}

impl InPlaceModule for FerrixVirtioModule {
    fn init(module: &'static ThisModule) -> impl PinInit<Self, Error> {
        try_pin_init!(Self {
            _driver <- driver::Registration::new(c"ferrix_virtio_probe", module),
        })
    }
}

module! {
    type: FerrixVirtioModule,
    name: "ferrix_virtio_probe",
    authors: ["The FERRIX Authors"],
    description: "FERRIX virtio probe driver",
    license: "GPL",
}
