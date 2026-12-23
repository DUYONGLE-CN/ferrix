// SPDX-License-Identifier: GPL-2.0-only

use core::ptr::{read_volatile, write_volatile};

pub const ARCH_NAME: &str = "aarch64";

/// PL011 UART base address on the QEMU `virt` machine.
const UART0: usize = 0x0900_0000;

const UARTDR: usize = 0x00;
const UARTFR: usize = 0x18;
const UARTIBRD: usize = 0x24;
const UARTFBRD: usize = 0x28;
const UARTLCR_H: usize = 0x2C;
const UARTCR: usize = 0x30;
const UARTIMSC: usize = 0x38;

pub fn serial_init() {
    unsafe {
        write_volatile((UART0 + UARTCR) as *mut u32, 0);
        write_volatile((UART0 + UARTIMSC) as *mut u32, 0);
        write_volatile((UART0 + UARTIBRD) as *mut u32, 13);
        write_volatile((UART0 + UARTFBRD) as *mut u32, 1);
        write_volatile((UART0 + UARTLCR_H) as *mut u32, 0x70);
        write_volatile((UART0 + UARTCR) as *mut u32, 0x301);
    }
}

pub fn serial_write_byte(byte: u8) {
    unsafe {
        while (read_volatile((UART0 + UARTFR) as *const u32) & (1 << 5)) != 0 {
            core::hint::spin_loop();
        }
        write_volatile((UART0 + UARTDR) as *mut u32, byte as u32);
    }
}

pub fn halt_loop() -> ! {
    loop {
        unsafe {
            core::arch::asm!("wfi", options(nomem, nostack));
        }
    }
}
