// SPDX-License-Identifier: GPL-2.0-only

use core::panic::PanicInfo;

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    crate::println!("\nFERRIX panic: {info}");
    crate::arch::halt_loop()
}
