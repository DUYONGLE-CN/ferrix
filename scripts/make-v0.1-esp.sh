#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Build a UEFI-bootable FAT ESP image and VMDK from an x86_64 bzImage that has
# the EFI stub, embedded initramfs and built-in cmdline configured.
# Usage: scripts/make-v0.1-esp.sh <bzImage> <output-dir>
set -euo pipefail

if [ $# -ne 2 ]; then
    echo "usage: $0 <bzImage> <output-dir>" >&2
    exit 2
fi

BZIMAGE="$1"
OUTDIR="$2"
mkdir -p "$OUTDIR"

IMG="$OUTDIR/ferrix-v0.1-x86_64.img"
VMDK="$OUTDIR/ferrix-v0.1-x86_64.vmdk"

rm -f "$IMG" "$VMDK"
truncate -s 64M "$IMG"
mkfs.vfat -F 32 -n FERRIXESP "$IMG" >/dev/null
mmd -i "$IMG" ::/EFI
mmd -i "$IMG" ::/EFI/BOOT
mcopy -i "$IMG" "$BZIMAGE" ::/EFI/BOOT/BOOTX64.EFI
qemu-img convert -f raw -O vmdk "$IMG" "$VMDK"
ls -lh "$IMG" "$VMDK"
