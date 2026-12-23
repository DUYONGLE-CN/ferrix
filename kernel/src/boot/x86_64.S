/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * FERRIX x86_64 M0 boot stub.
 *
 * QEMU loads this ELF via the Multiboot v1 protocol and enters _start in
 * 32-bit protected mode. We zero .bss, build 2 MiB identity page tables for
 * the first 4 GiB, enter long mode, and call the Rust entry point.
 */

.section .multiboot, "a"
.balign 4
multiboot_header:
    .long 0x1BADB002            /* magic */
    .long 0x00010003            /* flags: page-align modules, memory info, HAS_ADDR */
    .long 0xE4514FFB            /* checksum = -(magic + flags) */
    .long multiboot_header      /* header_addr (flat image loaded at 1 MiB) */
    .long 0x00100000            /* load_addr */
    .long 0                     /* load_end_addr: load the whole file */
    .long 0                     /* bss_end_addr: boot stub zeroes .bss itself */
    .long _start                /* entry_addr */

.section .text.boot, "ax"
.code32
.global _start
_start:
    cli
    cld

    /* Zero .bss (linker symbols cover all of it, including boot page tables). */
    mov edi, offset __bss_start
    mov ecx, offset __bss_end
    sub ecx, edi
    xor eax, eax
    rep stosb

    /* PML4[0] -> PDPT */
    mov eax, offset boot_pdpt
    or eax, 0x03
    mov [boot_pml4], eax

    /* PDPT[0..3] -> 4 page directories */
    mov edi, offset boot_pdpt
    mov eax, offset boot_pd
    or eax, 0x03
    mov ecx, 4
1:
    mov [edi], eax
    add eax, 4096
    add edi, 8
    loop 1b

    /* Fill 4 page directories with 2 MiB pages: identity map 0..4 GiB. */
    mov edi, offset boot_pd
    mov eax, 0x83
    mov ecx, 2048
2:
    mov [edi], eax
    add eax, 0x200000
    add edi, 8
    loop 2b

    lgdt [gdt64_ptr]

    /* Enable PAE. */
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax

    /* Load the PML4 physical address. */
    mov eax, offset boot_pml4
    mov cr3, eax

    /* Enable long mode (EFER.LME). */
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr

    /* Enable SSE (clear CR0.EM, set CR0.MP, CR4.OSFXSR | CR4.OSXMMEXCPT). */
    mov eax, cr0
    and ax, 0xFFFB
    or ax, 0x0002
    mov cr0, eax
    mov eax, cr4
    or eax, 0x0600
    mov cr4, eax

    /* Enable paging and protection: CR0.PG | CR0.PE. */
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax

    /* Far jump to 64-bit code segment 0x08. */
    .byte 0xEA
    .long long_mode
    .word 0x08

.code64
long_mode:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor ax, ax
    mov fs, ax
    mov gs, ax

    lea rsp, [rip + __stack_top]
    xor rbp, rbp

    call ferrix_main

3:
    cli
    hlt
    jmp 3b

.section .rodata
.balign 8
gdt64:
    .quad 0x0000000000000000    /* null */
    .quad 0x00AF9A000000FFFF    /* 0x08: 64-bit code */
    .quad 0x00CF92000000FFFF    /* 0x10: data */
gdt64_end:

gdt64_ptr:
    .word gdt64_end - gdt64 - 1
    .long gdt64

.section .bss
.balign 4096
boot_pml4:
    .space 4096
boot_pdpt:
    .space 4096
boot_pd:
    .space 16384
