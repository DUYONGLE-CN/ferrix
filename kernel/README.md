# FERRIX M0 prototype

This directory contains an independent minimal `#![no_std]` Rust kernel used to
bring up the FERRIX toolchain:

- x86_64: QEMU Multiboot v1 flat image, 32-bit stub enters long mode;
- aarch64: QEMU `virt` ELF boot, PL011 UART output;
- output: serial console.

It is **not** derived from Linux. The main FERRIX tree is the Linux 7.4-based
source in [`../linux/`](../linux/), where we experiment with adding small Rust
components in a `linux/ferrix/` layer.
This prototype remains as a small, fast testbed for boot, trap and Rust
bare-metal experiments. Like the rest of FERRIX it is licensed GPL-2.0-only.

## Usage

```sh
cargo xtask build --arch x86_64
cargo xtask build --arch aarch64
cargo xtask run --arch x86_64
cargo xtask run --arch aarch64
```
