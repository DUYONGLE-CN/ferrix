/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * FERRIX aarch64 M0 boot stub.
 *
 * QEMU `virt` loads this ELF with -kernel and jumps to _start at EL1 with the
 * MMU off. We mask interrupts, set up a stack, zero .bss, and call Rust.
 */

.section .text.boot, "ax"
.global _start
_start:
    msr daifset, #0xf

    adrp x1, __stack_top
    add x1, x1, :lo12:__stack_top
    mov sp, x1

    adrp x1, __bss_start
    add x1, x1, :lo12:__bss_start
    adrp x2, __bss_end
    add x2, x2, :lo12:__bss_end
1:
    cmp x1, x2
    b.hs 2f
    str xzr, [x1], #8
    b 1b
2:
    bl ferrix_main

3:
    wfi
    b 3b
