// SPDX-License-Identifier: GPL-2.0-only

//! Minimal FERRIX virtio-blk driver.
//!
//! Binds to a virtio block device (ID 2), reads its capacity, creates the
//! request virtqueue, and sends one raw read request for sector 0 to validate
//! the Rust virtqueue block data path. Full blk-mq disk registration is the
//! next step.

use kernel::{
    bindings,
    device,
    device_id::IdArray,
    driver,
    prelude::*,
    virtio, //
    InPlaceModule,
};

const VIRTIO_ID_BLK: u32 = 2;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;
const SECTOR_SIZE: usize = 512;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_BLK, VIRTIO_DEV_ANY_ID),
]);

struct FerrixVirtioBlk {
    _hdr: KVVec<u8>,
    _data: KVVec<u8>,
    _status: KVVec<u8>,
}

impl virtio::Driver for FerrixVirtioBlk {
    type Data<'bound> = Self;

    const ID_TABLE: virtio::IdTable = &VIRTIO_ID_TABLE;

    fn probe<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
    ) -> impl PinInit<Self, Error> + 'bound {
        let id = dev.id();
        pr_info!(
            "FERRIX virtio-blk: probing device={} vendor={:#x}\n",
            id.device,
            id.vendor
        );

        let mut cap_buf = [0u8; 8];
        dev.config_get(0, &mut cap_buf);
        let capacity = u64::from_le_bytes(cap_buf);
        pr_info!(
            "FERRIX virtio-blk: capacity={} sectors ({} bytes)\n",
            capacity,
            capacity.saturating_mul(SECTOR_SIZE as u64)
        );

        let vq = dev.find_one_vq(c"request", None)?;
        pr_info!("FERRIX virtio-blk: queue size={}\n", vq.size());
        dev.device_ready();

        // virtio_blk_outhdr: type=VIRTIO_BLK_T_IN (0), ioprio=0, sector=2
        // (ext4 superblock starts at byte 1024, i.e. sector 2).
        let mut hdr = KVVec::new();
        hdr.extend_from_slice(&[0u8; 16], GFP_KERNEL)?;
        hdr.as_mut_slice()[8..16].copy_from_slice(&2u64.to_le_bytes());

        let mut data = KVVec::new();
        data.extend_from_slice(&[0u8; SECTOR_SIZE], GFP_KERNEL)?;

        let mut status = KVVec::new();
        status.extend_from_slice(&[0xffu8], GFP_KERNEL)?;

        let mut hdr_sg = unsafe { core::mem::zeroed::<bindings::scatterlist>() };
        // SAFETY: `hdr` is a valid 16-byte buffer.
        unsafe {
            bindings::sg_init_one(&mut hdr_sg, hdr.as_slice().as_ptr().cast(), 16);
        }

        let mut in_sgs = unsafe { core::mem::zeroed::<[bindings::scatterlist; 2]>() };
        // SAFETY: `in_sgs` has space for two entries.
        unsafe {
            bindings::sg_init_table(in_sgs.as_mut_ptr(), 2);
            bindings::sg_set_buf(
                &mut in_sgs[0],
                data.as_slice().as_ptr().cast(),
                SECTOR_SIZE as u32,
            );
            bindings::sg_set_buf(
                &mut in_sgs[1],
                status.as_slice().as_ptr().cast(),
                1,
            );
        }

        let mut sgs: [*mut bindings::scatterlist; 2] =
            [&mut hdr_sg as *mut _, in_sgs.as_mut_ptr()];
        vq.add_sgs(
            &mut sgs,
            1,
            1,
            status.as_mut_slice().as_mut_ptr().cast(),
            GFP_KERNEL,
        )?;
        let kicked = vq.kick();

        let mut len: u32 = 0;
        let mut done = false;
        for _ in 0..1_000_000 {
            let ptr = vq.get_buf(&mut len);
            if !ptr.is_null() {
                done = true;
                break;
            }
            core::hint::spin_loop();
        }

        let magic = u16::from_le_bytes([data.as_slice()[56], data.as_slice()[57]]);
        pr_info!(
            "FERRIX virtio-blk: read sector 2 kick={} done={} len={} status={} ext4_magic={:#06x}\n",
            kicked,
            done,
            len,
            status.as_slice()[0],
            magic
        );

        let _ = done;
        Ok(Self {
            _hdr: hdr,
            _data: data,
            _status: status,
        })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        _this: Pin<&'bound Self::Data<'bound>>,
    ) {
        dev.del_vqs();
        pr_info!("FERRIX virtio-blk: removed\n");
    }
}

#[pin_data]
struct FerrixVirtioBlkModule {
    #[pin]
    _driver: driver::Registration<virtio::Adapter<FerrixVirtioBlk>>,
}

impl InPlaceModule for FerrixVirtioBlkModule {
    fn init(module: &'static ThisModule) -> impl PinInit<Self, Error> {
        try_pin_init!(Self {
            _driver <- driver::Registration::new(c"ferrix_virtio_blk", module),
        })
    }
}

module! {
    type: FerrixVirtioBlkModule,
    name: "ferrix_virtio_blk",
    authors: ["The FERRIX Authors"],
    description: "FERRIX virtio-blk driver",
    license: "GPL",
}
