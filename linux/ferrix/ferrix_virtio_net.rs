// SPDX-License-Identifier: GPL-2.0-only

//! Minimal FERRIX virtio-net driver.
//!
//! Binds to a virtio network device (ID 1), reads its MAC address, creates the
//! RX/TX queues and sends one ARP request frame to validate the Rust virtqueue
//! network TX path. Full netdev integration is the next step.

use kernel::{
    device,
    device_id::IdArray,
    driver,
    prelude::*,
    virtio, //
    InPlaceModule,
};

const VIRTIO_ID_NET: u32 = 1;
const VIRTIO_DEV_ANY_ID: u32 = 0xffff_ffff;
const VIRTIO_NET_HDR_LEN: usize = 12;
const ETH_FRAME_MIN: usize = 60;

static VIRTIO_ID_TABLE: IdArray<virtio::DeviceId, (), 1> = IdArray::new_without_index([
    virtio::DeviceId::new(VIRTIO_ID_NET, VIRTIO_DEV_ANY_ID),
]);

struct FerrixVirtioNet {
    _tx: KVVec<u8>,
}

fn build_arp_request(mac: [u8; 6]) -> [u8; ETH_FRAME_MIN] {
    let mut frame = [0u8; ETH_FRAME_MIN];

    // Ethernet destination: broadcast.
    for byte in &mut frame[0..6] {
        *byte = 0xff;
    }
    frame[6..12].copy_from_slice(&mac);
    frame[12..14].copy_from_slice(&0x0806u16.to_be_bytes()); // ARP

    // ARP request: who-has 10.0.2.2 tell 10.0.2.15.
    frame[14..16].copy_from_slice(&0x0001u16.to_be_bytes()); // htype Ethernet
    frame[16..18].copy_from_slice(&0x0800u16.to_be_bytes()); // ptype IPv4
    frame[18] = 6;
    frame[19] = 4;
    frame[20..22].copy_from_slice(&0x0001u16.to_be_bytes()); // request
    frame[22..28].copy_from_slice(&mac);
    frame[28..32].copy_from_slice(&[10, 0, 2, 15]);
    // target hardware address left zero
    frame[38..42].copy_from_slice(&[10, 0, 2, 2]);

    frame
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

        let frame = build_arp_request(mac);
        let mut tx = KVVec::new();
        tx.extend_from_slice(&[0u8; VIRTIO_NET_HDR_LEN], GFP_KERNEL)?;
        tx.extend_from_slice(&frame, GFP_KERNEL)?;

        tx_vq.add_outbuf_single(tx.as_slice(), GFP_KERNEL)?;
        let kicked = tx_vq.kick();

        let mut len: u32 = 0;
        let mut done = false;
        for _ in 0..1_000_000 {
            let ptr = tx_vq.get_buf(&mut len);
            if !ptr.is_null() {
                done = true;
                break;
            }
            core::hint::spin_loop();
        }
        pr_info!(
            "FERRIX virtio-net: ARP request sent kick={} done={} len={}\n",
            kicked,
            done,
            len
        );

        Ok(Self { _tx: tx })
    }

    fn unbind<'bound>(
        dev: &'bound virtio::Device<device::Core<'_>>,
        _this: Pin<&'bound Self::Data<'bound>>,
    ) {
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
