# FERRIX

FERRIX is an **early-stage experimental fork of Linux 7.4.0** that explores adding Rust components incrementally, using the mechanisms already provided by the Linux kernel (Rust-for-Linux, Kconfig, KUnit).

It is **not** a from-scratch Rust kernel, and it does not claim to replace Linux.

> Linux is a registered trademark of Linus Torvalds. FERRIX is an independent project and is not affiliated with or endorsed by the Linux Foundation or Linus Torvalds.

中文说明见 [`README.zh-CN.md`](README.zh-CN.md)。

## Status (early experiment)

The repository currently contains:

- `linux/`: the Linux 7.4.0 upstream source tree, with all original copyright and license notices preserved. Only a small number of files have been changed; the changes are recorded in [`docs/modifications.md`](docs/modifications.md).
- `linux/ferrix/`: a small experimental FERRIX layer written in Rust, with C/Rust selectable components where the default remains the original C implementation.
- `kernel/`: a tiny independent `#![no_std]` boot prototype used only to explore bare-metal Rust tooling.
- `docs/`: reproducible build notes, ABI notes, licensing notes, and the roadmap.

**The vast majority of the code is still upstream Linux C.** FERRIX-authored code is currently only a few hundred lines of Rust. Nothing here is production-ready; no performance, security, or completeness claims are made. Expect rough edges and breakage.

## What is verified today

The following was tested on QEMU `x86_64` and `aarch64`:

- `CONFIG_RUST=y` builds and runs upstream Rust samples.
- `ferrix_hello`: minimal Rust module.
- `ferrix_dev`: a small misc character device (`/dev/ferrix`) with read/write and ioctls.
- Rust replacements for `lib/bcd.c`, `lib/memweight.c`, `lib/ctype.c`,
  `lib/rbtree.c`, `lib/sort.c`, `lib/list_sort.c`, `lib/string_helpers.c`,
  `lib/bitmap.c`, `lib/bitmap-str.c`, `lib/hexdump.c`, `lib/dec_and_lock.c`,
  `lib/bitrev.c`, `lib/argv_split.c`, `lib/bsearch.c`, `lib/hweight.c`,
  `lib/idr.c`, and `lib/find_bit.c`, selectable via Kconfig (the default remains
  C; `lib/bitrev.c`/`lib/hweight.c` apply with their generic configs) and
  covered by KUnit tests.
  `lib/xarray.c` is replaced in Rust when `FERRIX_RUST_XARRAY` is enabled:
  all 41/41 exported symbols are provided and `lib/xarray.o` is skipped
  (KUnit `ferrix_xarray` 7/7).
  `lib/radix-tree.c` is also replaced when `FERRIX_RUST_RADIX_TREE` is enabled,
  covering the legacy radix-tree API, node preloading, tags/iterators and the
  IDR helper paths (`lib/radix-tree.o` is skipped; KUnit `ferrix_radix_tree` 3/3).
  `lib/min_heap.c` follows the same C/Rust toggle via `FERRIX_RUST_MIN_HEAP`
  (10 exported `__min_heap_*` operations; `lib/min_heap.o` skipped; KUnit
  `ferrix_min_heap` 3/3). `lib/memcat_p.c` and `lib/check_signature.c` have
  Rust toggles `FERRIX_RUST_MEMCAT_P`/`FERRIX_RUST_CHECK_SIGNATURE`
  (KUnit `ferrix_memcat_p` 2/2, `ferrix_check_signature` 2/2).
  `lib/uuid.c` is replaced via `FERRIX_RUST_UUID` (UUID/GUID generation,
  validation and parsing; `lib/uuid.o` skipped; KUnit `ferrix_uuid` 2/2).
  `lib/win_minmax.c` is replaced via `FERRIX_RUST_WIN_MINMAX` (windowed
  min/max tracker; `lib/win_minmax.o` skipped; KUnit `ferrix_win_minmax` 2/2).
- Minimal `rust/kernel` virtio abstractions and a `virtio-rng` probe driver.
- Minimal Rust `virtio-console` input/output path through a QEMU virtconsole chardev.
- Rust `virtio-blk` driver registered through blk-mq as `/dev/vda`, with synchronous
  read/write; ext4 filesystems on it can be mounted read-write and used as a
  `switch_root` root via the initramfs.
- Rust `virtio-net` driver that registers an Ethernet net_device (`eth0`) and passes
  ping traffic using virtqueue interrupt callbacks with RX/TX NAPI and GRO
  (verified with QEMU user networking), plus DHCP via `udhcpc` and root public-key
  SSH login via OpenSSH.
  (Earlier raw ARP TX and polling/synchronous-TX probes are preserved in the
  history and logs.)

- Static userspace ABI smoke test (`tests/ferrix-abi-smoke.c`) and a QEMU
  regression runner (`scripts/v0.1-regress-qemu.sh`) covering KUnit, ABI,
  DHCP/ping, ext4 read/write, and rootfs smoke on both architectures.

Exact commands, kernel build numbers, and logs are in [`docs/baseline.md`](docs/baseline.md) and [`docs/v0.1.md`](docs/v0.1.md).

## What this is not

- Not a complete Rust rewrite of Linux.
- Not an officially supported Linux fork or a Linux distribution.
- Not production-ready, security-hardened, or performance-tuned.
- Not affiliated with or endorsed by the Linux kernel community, the Linux Foundation, or Linus Torvalds.

## Repository layout

| Path | Description |
| --- | --- |
| `linux/` | Linux 7.4.0 upstream source tree (GPL-2.0-only; original copyright and SPDX notices preserved) |
| `linux/ferrix/` | Small experimental FERRIX Rust modules and C/Rust selectable helpers |
| `kernel/` | Independent minimal M0 boot prototype (GPL-2.0-only) |
| `xtask/` | Build and QEMU helper for the prototype |
| `linker/` | Linker scripts for the prototype |
| `docs/` | Build notes, ABI notes, licensing notes, roadmap |
| `COPYING`, `LICENSE`, `LICENSES/` | GPL-2.0-only and upstream license texts |
| `ATTRIBUTION.md` | Upstream attribution and list of changes |

## Building and testing

The kernel uses the standard Linux build system from `linux/` (see the upstream
documentation and `docs/baseline.md` for the exact configuration used here). The
independent M0 prototype is built with `cargo xtask`.

All current experiments are run under QEMU; see `docs/baseline.md` and
`docs/v0.1.md` for verified configurations.

## License and attribution

- FERRIX-authored code is licensed under **GPL-2.0-only**.
- `linux/` contains upstream Linux 7.4.0 code and retains its original licenses
  and copyright notices. See `COPYING`, `LICENSE`, and `LICENSES/`.
- See [`ATTRIBUTION.md`](ATTRIBUTION.md) for upstream attribution and a record of
  modifications.

## Releases

The first experimental v0.1 artifacts and their verification notes are described
in [`docs/release-v0.1.md`](docs/release-v0.1.md). They are test images for
QEMU/VMware, not production releases.

## Contributing

This is a learning and research project. Feedback, corrections, and small focused
contributions are welcome. Please read [`CONTRIBUTING.md`](CONTRIBUTING.md)
(DCO sign-off, no CLA). If you find a compatibility, licensing, or attribution
problem, please open an issue — we would rather fix it than argue.

Thanks to all Linux kernel contributors; this experiment is only possible because
of their work.
