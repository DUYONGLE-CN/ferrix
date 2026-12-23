#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Boot the FERRIX v0.1 minimal rootfs in QEMU.
# Usage: scripts/v0.1-run-qemu.sh [x86_64|aarch64]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="${1:-x86_64}"
EXTRA_APPEND="${FERRIX_APPEND:-}"

case "$ARCH" in
    x86_64)
        # bzImage has EFI stub + embedded Alpine rootfs + built-in cmdline.
        # Append ttyS0 last so QEMU's serial stdio is the interactive console.
        QEMU="${QEMU_X86_64:-qemu-system-x86_64}"
        exec "$QEMU" -machine q35 \
            -kernel "$ROOT/build/v0.1/x86_64-gui/bzImage" \
            -append "console=ttyS0 rdinit=/init $EXTRA_APPEND" \
            -m 1024 -display none -serial stdio -monitor none -no-reboot
        ;;
    aarch64)
        QEMU="${QEMU_AARCH64:-qemu-system-aarch64}"
        exec "$QEMU" -machine virt -cpu cortex-a72 -m 1024 \
            -kernel "$ROOT/build/v0.1/aarch64/Image" \
            -initrd "$ROOT/build/v0.1/aarch64/rootfs.cpio.gz" \
            -append "console=ttyAMA0 rdinit=/init $EXTRA_APPEND" \
            -display none -serial stdio -monitor none -no-reboot
        ;;
    *)
        echo "usage: $0 [x86_64|aarch64]" >&2
        exit 2
        ;;
esac
