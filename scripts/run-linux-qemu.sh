#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Boot a stored Linux 7.4 baseline, CONFIG_RUST or FERRIX module image in QEMU.
# Usage: scripts/run-linux-qemu.sh [x86_64|aarch64] [baseline|rust|ferrix|ferrix-dev|ferrix-bcd|ferrix-memweight]
# Extra kernel command line: FERRIX_APPEND='kunit.enable=1 kunit.filter_glob=ferrix_bcd'
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="${1:-x86_64}"
MODE="${2:-baseline}"
EXTRA_APPEND="${FERRIX_APPEND:-}"

case "$ARCH" in
    x86_64)
        IMG="$ROOT/build/$MODE/x86_64/bzImage"
        INITRD="$ROOT/build/$MODE/x86_64/initramfs.cpio.gz"
        QEMU="${QEMU_X86_64:-qemu-system-x86_64}"
        exec "$QEMU" \
            -kernel "$IMG" -initrd "$INITRD" \
            -append "console=ttyS0 rdinit=/init $EXTRA_APPEND" \
            -m 1024 -display none -serial stdio -monitor none -no-reboot
        ;;
    aarch64)
        IMG="$ROOT/build/$MODE/aarch64/Image"
        INITRD="$ROOT/build/$MODE/aarch64/initramfs.cpio.gz"
        QEMU="${QEMU_AARCH64:-qemu-system-aarch64}"
        exec "$QEMU" -machine virt -cpu cortex-a72 \
            -kernel "$IMG" -initrd "$INITRD" \
            -append "console=ttyAMA0 rdinit=/init $EXTRA_APPEND" \
            -m 1024 -display none -serial stdio -monitor none -no-reboot
        ;;
    *)
        echo "usage: $0 [x86_64|aarch64] [baseline|rust|ferrix|ferrix-dev|ferrix-bcd|ferrix-memweight]" >&2
        exit 2
        ;;
esac
