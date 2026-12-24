#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Assemble the FERRIX v0.1 release artifacts from built kernels and rootfs trees.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="${FERRIX_BUILD:-$HOME/ferrix-build}"
OUT="${1:-$ROOT/build/release/v0.1}"

BZIMAGE="${BZIMAGE:-$BUILD/out-x86_64/arch/x86/boot/bzImage}"
ARM_IMAGE="${ARM_IMAGE:-$BUILD/out-arm64/arch/arm64/boot/Image}"
ARM_INITRD="${ARM_INITRD:-$BUILD/v0.1/rootfs-aarch64.cpio.gz}"
X86_ROOTFS="${X86_ROOTFS:-$BUILD/v0.1/rootfs-x86_64}"
ARM_ROOTFS="${ARM_ROOTFS:-$BUILD/v0.1/rootfs-aarch64}"

for f in "$BZIMAGE" "$ARM_IMAGE" "$ARM_INITRD"; do
    if [ ! -f "$f" ]; then
        echo "missing build artifact: $f" >&2
        exit 1
    fi
done

mkdir -p "$OUT/x86_64" "$OUT/aarch64"
rm -f "$OUT"/x86_64/* "$OUT"/aarch64/* "$OUT/SHA256SUMS"

cp "$BZIMAGE" "$OUT/x86_64/ferrix-v0.1-x86_64-bzImage"
"$ROOT/scripts/make-v0.1-esp.sh" "$BZIMAGE" "$OUT/x86_64"
cp "$ARM_IMAGE" "$OUT/aarch64/ferrix-v0.1-aarch64-Image"
cp "$ARM_INITRD" "$OUT/aarch64/ferrix-v0.1-aarch64-rootfs.cpio.gz"

make_ext4() {
    local rootfs="$1" dst="$2"
    if [ ! -d "$rootfs" ]; then
        echo "rootfs directory not found, skipping $dst" >&2
        return 0
    fi
    local raw
    raw="$(mktemp /tmp/ferrix-ext4-release-XXXXXX.img)"
    truncate -s 128M "$raw"
    mke2fs -t ext4 -F -q -d "$rootfs" "$raw"
    gzip -9 -c "$raw" > "$dst"
    rm -f "$raw"
}

make_ext4 "$X86_ROOTFS" "$OUT/x86_64/ferrix-v0.1-x86_64-rootfs.ext4.gz"
make_ext4 "$ARM_ROOTFS" "$OUT/aarch64/ferrix-v0.1-aarch64-rootfs.ext4.gz"

if [ -f "$ROOT/docs/release-v0.1.md" ]; then
    cp "$ROOT/docs/release-v0.1.md" "$OUT/RELEASE-v0.1.md"
fi

(
    cd "$OUT"
    sha256sum \
        x86_64/ferrix-v0.1-x86_64-bzImage \
        x86_64/ferrix-v0.1-x86_64.img \
        x86_64/ferrix-v0.1-x86_64.vmdk \
        x86_64/ferrix-v0.1-x86_64.vmx \
        x86_64/ferrix-v0.1-x86_64-rootfs.ext4.gz \
        aarch64/ferrix-v0.1-aarch64-Image \
        aarch64/ferrix-v0.1-aarch64-rootfs.cpio.gz \
        aarch64/ferrix-v0.1-aarch64-rootfs.ext4.gz \
        > SHA256SUMS
)

find "$OUT" -maxdepth 2 -type f -printf '%10s  %p\n' | sort -k2
