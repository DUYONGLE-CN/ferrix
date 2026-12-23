// SPDX-License-Identifier: GPL-2.0-only

//! FERRIX virtio-blk driver.
//!
//! Binds to a virtio block device (ID 2), registers a blk-mq disk with the
//! block layer, and serves synchronous read/write/flush requests over the
//! virtio request queue. Registers `/dev/vda` so the Linux VFS can mount a
//! root filesystem on it.

use kernel::{
    bindings,
    block::mq::{
        gen_disk::{
            GenDisk,
            GenDiskBuilder, //
        },
        Operations,
        Request,
        TagSet,
    },
    device,
    device_id::IdArray,
    driver,
    new_mutex,
    prelude::*,
    sync::{
        aref::ARef,
        Arc,
        ArcBorrow,
        Mutex, //
    },
    virtio, //
    InPlaceModule,
};

const VIRTIO_ID_BLK: u32 = 2;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;
const SECTOR_SIZE: usize = 512;

// Virtio-blk request types (from include/uapi/linux/virtio_blk.h).
const VIRTIO_BLK_T_IN: u32 = 0;
const VIRTIO_BLK_T_OUT: u32 = 1;
const VIRTIO_BLK_T_FLUSH: u32 = 4;

/// Maximum number of scatterlist entries we map from one block request.
const MAX_SG: usize = 32;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_BLK, VIRTIO_DEV_ANY_ID),
]);

/// Per-device virtio-blk queue state shared with the blk-mq callbacks.
struct FerrixBlkQueue {
    vq: virtio::VirtQueue,
}

struct FerrixVirtioBlk {
    // The queue is owned by the gendisk's queue data (an `Arc` clone is
    // stored by `GenDiskBuilder::build`). We keep the gendisk alive here.
    disk: Arc<Mutex<Option<GenDisk<FerrixVirtioBlk>>>>,
}

impl FerrixVirtioBlk {
    /// Executes one block request synchronously by polling the virtqueue.
    fn run_request(queue: &FerrixBlkQueue, rq: &Request<Self>) -> Result<bool> {
        let req_op = rq.op();
        let sector = rq.sector();
        let bytes = rq.bytes();
        let vtype = match req_op {
            x if x == bindings::req_op_REQ_OP_READ as u32 => VIRTIO_BLK_T_IN,
            x if x == bindings::req_op_REQ_OP_WRITE as u32 => VIRTIO_BLK_T_OUT,
            x if x == bindings::req_op_REQ_OP_FLUSH as u32 => VIRTIO_BLK_T_FLUSH,
            _ => {
                pr_warn!(
                    "FERRIX vda: unsupported request op={} sector={}\n",
                    req_op,
                    sector
                );
                return Ok(false);
            }
        };

        let nsegs = rq.nr_phys_segments() as usize;
        if nsegs > MAX_SG {
            pr_err!(
                "FERRIX vda: request needs too many segments ({} > {})\n",
                nsegs,
                MAX_SG
            );
            return Ok(false);
        }

        // DMA-visible header and status buffers. These must not be on the
        // kernel stack (which may be vmalloc-backed with CONFIG_VMAP_STACK).
        let mut hdr = KVVec::new();
        hdr.extend_from_slice(&[0u8; 16], GFP_ATOMIC)?;
        hdr.as_mut_slice()[0..4].copy_from_slice(&vtype.to_le_bytes());
        hdr.as_mut_slice()[8..16].copy_from_slice(&sector.to_le_bytes());

        let mut status = KVVec::new();
        status.extend_from_slice(&[0xffu8], GFP_ATOMIC)?;

        let mut hdr_sg = unsafe { core::mem::zeroed::<bindings::scatterlist>() };
        // SAFETY: `hdr` is a valid 16-byte buffer that lives until completion.
        unsafe {
            bindings::sg_init_one(&mut hdr_sg, hdr.as_slice().as_ptr().cast(), 16);
        }

        let mut status_sg = unsafe { core::mem::zeroed::<bindings::scatterlist>() };
        // SAFETY: `status` is a valid 1-byte buffer that lives until completion.
        unsafe {
            bindings::sg_init_one(&mut status_sg, status.as_slice().as_ptr().cast(), 1);
        }

        let mut data_sgs = unsafe { core::mem::zeroed::<[bindings::scatterlist; MAX_SG]>() };
        let data_nsegs = if bytes == 0 || vtype == VIRTIO_BLK_T_FLUSH {
            0
        } else {
            rq.map_sg(&mut data_sgs)?
        };

        let mut sgs = [core::ptr::null_mut::<bindings::scatterlist>(); 3];
        sgs[0] = &mut hdr_sg;
        sgs[1] = data_sgs.as_mut_ptr();
        sgs[2] = &mut status_sg;

        let (out_sgs, in_sgs) = match vtype {
            VIRTIO_BLK_T_IN => (1u32, if data_nsegs > 0 { 2u32 } else { 1u32 }),
            VIRTIO_BLK_T_OUT => (if data_nsegs > 0 { 2u32 } else { 1u32 }, 1u32),
            _ => (1u32, 1u32),
        };
        if data_nsegs == 0 {
            // For a zero-data read/write the data chain is absent; keep the
            // status chain at sgs[1].
            sgs[1] = &mut status_sg;
        }

        queue.vq.add_sgs(
            &mut sgs,
            out_sgs,
            in_sgs,
            hdr.as_slice().as_ptr() as *mut core::ffi::c_void,
            GFP_ATOMIC,
        )?;
        queue.vq.kick();

        let mut len: u32 = 0;
        let mut done = false;
        for _ in 0..10_000_000 {
            let ptr = queue.vq.get_buf(&mut len);
            if !ptr.is_null() {
                done = true;
                break;
            }
            core::hint::spin_loop();
        }

        let status_byte = status.as_slice()[0];
        pr_info!(
            "FERRIX vda: op={} sector={} bytes={} segs={} done={} len={} status={}\n",
            req_op,
            sector,
            bytes,
            data_nsegs,
            done,
            len,
            status_byte
        );

        Ok(done && status_byte == 0)
    }
}

#[vtable]
impl Operations for FerrixVirtioBlk {
    type QueueData = Arc<FerrixBlkQueue>;

    fn queue_rq(queue_data: ArcBorrow<'_, FerrixBlkQueue>, rq: ARef<Request<Self>>, _is_last: bool) -> Result {
        let ok = match Self::run_request(&queue_data, &rq) {
            Ok(ok) => ok,
            Err(e) => {
                pr_err!("FERRIX vda: request failed: {:?}\n", e);
                false
            }
        };

        if ok {
            if let Err(_rq) = Request::end_ok(rq) {
                pr_err!("FERRIX vda: end_ok failed (extra request reference)\n");
            }
        } else if let Err(_rq) = Request::end_err(rq) {
            pr_err!("FERRIX vda: end_err failed (extra request reference)\n");
        }

        Ok(())
    }

    fn commit_rqs(_queue_data: ArcBorrow<'_, FerrixBlkQueue>) {}

    fn complete(rq: ARef<Request<Self>>) {
        let _ = Request::end_ok(rq);
    }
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

        let queue = Arc::new(FerrixBlkQueue { vq }, GFP_KERNEL)?;

        let tagset: Arc<TagSet<FerrixVirtioBlk>> =
            Arc::pin_init(TagSet::new(1, 1, 1), GFP_KERNEL)?;

        let disk = GenDiskBuilder::new()
            .capacity_sectors(capacity)
            .logical_block_size(512)?
            .physical_block_size(512)?
            .max_segments(MAX_SG as u16)
            .build(fmt!("vda"), tagset, queue.clone())?;

        pr_info!("FERRIX virtio-blk: registered /dev/vda\n");

        let disk = Arc::pin_init(new_mutex!(Some(disk)), GFP_KERNEL)?;

        Ok(Self { disk })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        this: Pin<&'bound Self::Data<'bound>>,
    ) {
        // Remove the disk from the block layer before releasing the virtqueue.
        let disk = {
            let mut guard = this.disk.lock();
            guard.take()
        };
        drop(disk);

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
