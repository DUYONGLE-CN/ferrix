// SPDX-License-Identifier: GPL-2.0-only

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

mod arch;
mod console;
mod panic;

use core::arch::global_asm;

#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("boot/x86_64.S"));

#[cfg(target_arch = "aarch64")]
global_asm!(include_str!("boot/aarch64.S"));

#[unsafe(no_mangle)]
pub extern "C" fn ferrix_main() -> ! {
    console::init();

    crate::println!();
    crate::println!("FERRIX kernel {} [{}]", env!("CARGO_PKG_VERSION"), arch::ARCH_NAME);
    crate::println!("M0: booted, serial online, nothing else yet.");

    arch::halt_loop()
}
