// SPDX-License-Identifier: GPL-2.0-only

#[cfg(target_arch = "x86_64")]
#[path = "x86_64.rs"]
mod imp;

#[cfg(target_arch = "aarch64")]
#[path = "aarch64.rs"]
mod imp;

pub use imp::{ARCH_NAME, halt_loop, serial_init, serial_write_byte};
