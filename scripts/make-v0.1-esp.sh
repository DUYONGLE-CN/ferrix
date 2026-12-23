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

cat > "$OUTDIR/ferrix-v0.1-x86_64.vmx" <<'EOF'
.encoding = "UTF-8"
config.version = "8"
virtualHW.version = "16"
pciBridge0.present = "TRUE"
pciBridge4.present = "TRUE"
pciBridge4.virtualDev = "pcieRootPort"
pciBridge4.functions = "8"
pciBridge5.present = "TRUE"
pciBridge5.virtualDev = "pcieRootPort"
pciBridge5.functions = "8"
pciBridge6.present = "TRUE"
pciBridge6.virtualDev = "pcieRootPort"
pciBridge6.functions = "8"
pciBridge7.present = "TRUE"
pciBridge7.virtualDev = "pcieRootPort"
pciBridge7.functions = "8"
vmci0.present = "TRUE"
hpet0.present = "TRUE"
nvram = "ferrix-v0.1-x86_64.nvram"
displayName = "FERRIX v0.1 x86_64"
guestOS = "other-64"
firmware = "efi"
uefi.secureBoot.enabled = "FALSE"
memsize = "1024"
numvcpus = "1"
sata0.present = "TRUE"
sata0:0.present = "TRUE"
sata0:0.fileName = "ferrix-v0.1-x86_64.vmdk"
sata0:0.deviceType = "disk"
sata0:0.startConnected = "TRUE"
ethernet0.present = "TRUE"
ethernet0.connectionType = "nat"
ethernet0.virtualDev = "e1000e"
ethernet0.addressType = "generated"
serial0.present = "TRUE"
serial0.fileType = "file"
serial0.fileName = "ferrix-v0.1-serial.log"
usb.present = "TRUE"
ehci.present = "TRUE"
usb_xhci.present = "TRUE"
sound.present = "FALSE"
floppy0.present = "FALSE"
EOF

ls -lh "$IMG" "$VMDK" "$OUTDIR/ferrix-v0.1-x86_64.vmx"
