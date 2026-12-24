# FERRIX v0.1

FERRIX v0.1 is an early, experimental fork of **Linux 7.4.0** that adds a small
set of Rust components to the Linux kernel through the existing Rust-for-Linux,
Kconfig and KUnit mechanisms. It is **not** a from-scratch Rust kernel and is
not production-ready.

- License: GPL-2.0-only (see `COPYING`, `LICENSE`, `LICENSES/`, `ATTRIBUTION.md`)
- Upstream base: Linux 7.4.0 ("Baby Opossum Posse")
- Supported test targets: QEMU x86_64 (`q35` / UEFI) and aarch64 (`virt`)
- Independence notice: Linux is a registered trademark of Linus Torvalds.
  FERRIX is not affiliated with or endorsed by the Linux Foundation or Linus
  Torvalds.

## What is included

- Full Linux 7.4.0 tree under `linux/` with upstream copyright and license
  notices preserved; local changes are listed in `docs/modifications.md`.
- FERRIX Rust layer under `linux/ferrix/`:
  - `ferrix_hello` minimal Rust module.
  - `ferrix_dev` misc character device `/dev/ferrix` with read/write/ioctl.
  - Rust replacements for `lib/bcd.c` and `lib/memweight.c` (KUnit-tested;
    Kconfig-selectable; C remains the default).
  - Minimal Rust `virtio-console` input/output path.
  - Rust `virtio-blk` driver registered through blk-mq as `/dev/vda`,
    supporting synchronous read/write and ext4 mounting, including an initramfs
    `switch_root` path to an external ext4 root.
  - Rust `virtio-net` driver registering `eth0`, with RX/TX virtqueue interrupt
    callbacks, RX/TX NAPI and GRO, asynchronous TX completion cookie recycling,
    DHCP (`udhcpc`) validation, and root public-key SSH validation using
    OpenSSH in the test rootfs.
- `tests/ferrix-abi-smoke.c`: static userspace ABI smoke test (syscalls, file
  I/O, fork/pipe/wait, mmap, time, socket), plus
  `scripts/v0.1-regress-qemu.sh` for local dual-architecture QEMU regression.

## Release artifacts

- `x86_64/ferrix-v0.1-x86_64-bzImage`: x86_64 kernel with EFI stub and embedded
  Alpine 3.25.1 initramfs.
- `x86_64/ferrix-v0.1-x86_64.img`: 64 MiB FAT32 UEFI ESP containing
  `EFI/BOOT/BOOTX64.EFI`.
- `x86_64/ferrix-v0.1-x86_64.vmdk` and `x86_64/ferrix-v0.1-x86_64.vmx`:
  VMware Workstation VMX + VMDK (open the `.vmx`, not the `.vmdk`; UEFI,
  Secure Boot disabled, SATA disk, e1000e NAT, serial log to
  `ferrix-v0.1-serial.log`).
- `x86_64/ferrix-v0.1-x86_64-rootfs.ext4.gz`: compressed 128 MiB ext4 rootfs
  built from the test rootfs tree.
- `aarch64/ferrix-v0.1-aarch64-Image`: aarch64 kernel.
- `aarch64/ferrix-v0.1-aarch64-rootfs.cpio.gz`: initramfs/rootfs for
  `-initrd`.
- `aarch64/ferrix-v0.1-aarch64-rootfs.ext4.gz`: compressed 128 MiB ext4 rootfs
  built from the test rootfs tree.
- `SHA256SUMS`: checksums for the above artifacts.

## Quick start

x86_64 QEMU (serial console):

```sh
qemu-system-x86_64 -machine q35 -m 1024 \
  -kernel x86_64/ferrix-v0.1-x86_64-bzImage \
  -append "console=ttyS0 rdinit=/init" \
  -nographic -no-reboot
```

x86_64 with a writable external ext4 root and networking:

```sh
gunzip -c x86_64/ferrix-v0.1-x86_64-rootfs.ext4.gz > /tmp/ferrix-root.ext4
qemu-system-x86_64 -machine q35 -m 1024 \
  -kernel x86_64/ferrix-v0.1-x86_64-bzImage \
  -drive if=none,id=hd0,file=/tmp/ferrix-root.ext4,format=raw \
  -device virtio-blk-pci,drive=hd0 \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
  -append "console=ttyS0 rdinit=/init ferrix.root=/dev/vda" \
  -nographic -no-reboot
```

aarch64 QEMU:

```sh
qemu-system-aarch64 -machine virt -cpu cortex-a72 -m 1024 \
  -kernel aarch64/ferrix-v0.1-aarch64-Image \
  -initrd aarch64/ferrix-v0.1-aarch64-rootfs.cpio.gz \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
  -append "console=ttyAMA0 rdinit=/init" \
  -nographic -no-reboot
```

VMware: extract the x86_64 files and open `ferrix-v0.1-x86_64.vmx` in VMware
Workstation (UEFI, Secure Boot off). Do not open the `.vmdk` directly.

## Test flags (kernel command line)

- `ferrix.test=1`: run rootfs smoke, ext4 mount/write if `/dev/vda` exists, then
  power off.
- `ferrix.root=/dev/vda`: mount external ext4 on `/dev/vda` and `switch_root`
  into it.
- `ferrix.net.test=1`: bring up `eth0`, run 3 pings to `10.0.2.2`.
- `ferrix.net.dhcp=1`: use `udhcpc` instead of static `10.0.2.15/24`.
- `ferrix.abi.test=1`: run `/usr/bin/ferrix-abi-smoke`.
- `ferrix.ssh.test=1`: start OpenSSH `sshd` on port 22 and stay alive (requires
  a public key in rootfs `/root/.ssh/authorized_keys`; combine with
  `-netdev user,hostfwd=tcp:127.0.0.1:2222-:22`). The build tree used for local
  SSH validation generated a temporary test key; it is not part of the source
  repository. Replace `/root/.ssh/authorized_keys` with your own key before
  using SSH.

## Verification summary

Both architectures were booted under QEMU in the build environment:

- KUnit: `ferrix_bcd` 2/2 pass, `ferrix_memweight` 2/2 pass.
- ABI smoke: `FERRIX-ABI-TEST: PASS` (x86_64 `struct stat=144`, aarch64
  `struct stat=128`).
- virtio-blk: `/dev/vda` ext4 mount, write test and unmount; `e2fsck -fn`
  clean on the test images.
- virtio-net: DHCP lease `10.0.2.15` from `10.0.2.2`, 3 ICMP echoes with
  0% loss, SSH public-key login output `FERRIX-SSH-OK`.
- Logs are in `build/logs/` in the development tree and are not shipped as
  release assets.

## Known limitations

- Experimental; no production, security or performance claims.
- Most code remains upstream Linux C. Rust replacements cover only the small
  components listed above; C implementations remain default via Kconfig where
  selectable.
- virtio-console does not register hvc/tty or support control/multi-port queues
  yet.
- virtio-blk is a single-tag synchronous request path; no async completion or
  error-recovery stress yet.
- virtio-net has single RX/TX queues and NAPI; TX ring-full backpressure,
  multi-queue, checksum offloads, and multi-net_device support are not complete.
- aarch64 release validation uses QEMU `-kernel` + `-initrd`; no aarch64 UEFI
  image is included in v0.1.
- The test rootfs includes Alpine 3.25.1 and OpenSSH packages for validation;
  review third-party licenses and configuration before any broader use.
- Full Linux-kernel x86_64 + aarch64 CI on GitHub-hosted runners is not enabled
  yet; CI currently runs the standalone prototype build/smoke and host-side
  script/ABI checks.

## Thanks

Thank you to all Linux kernel contributors; FERRIX exists only because of their
work.
