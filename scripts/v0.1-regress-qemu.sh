#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# FERRIX v0.1 QEMU regression runner (x86_64 / aarch64).
#
# Requires built artifacts (override with env vars):
#   FERRIX_BUILD (default: $HOME/ferrix-build)
#   X86_KERNEL, ARM_KERNEL, ARM_INITRD, EXT4_IMG
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="${FERRIX_BUILD:-$HOME/ferrix-build}"
OUT="${FERRIX_LOG_DIR:-$ROOT/build/logs}"
X86_KERNEL="${X86_KERNEL:-$BUILD/out-x86_64/arch/x86/boot/bzImage}"
ARM_KERNEL="${ARM_KERNEL:-$BUILD/out-arm64/arch/arm64/boot/Image}"
ARM_INITRD="${ARM_INITRD:-$BUILD/v0.1/rootfs-aarch64.cpio.gz}"
EXT4_IMG="${EXT4_IMG:-$BUILD/v0.1/ext4-test.img}"
QEMU_X86="${QEMU_X86_64:-qemu-system-x86_64}"
QEMU_ARM="${QEMU_AARCH64:-qemu-system-aarch64}"
MODE="${1:-all}"

mkdir -p "$OUT"

check_log() {
    local log="$1" arch="$2"
    local patterns=(
        "# ferrix_bcd: pass:2 fail:0 skip:0 total:2"
        "# ferrix_memweight: pass:2 fail:0 skip:0 total:2"
        "# ferrix_ctype: pass:2 fail:0 skip:0 total:2"
        "# ferrix_rbtree: pass:3 fail:0 skip:0 total:3"
        "# ferrix_sort: pass:3 fail:0 skip:0 total:3"
        "# ferrix_list_sort: pass:3 fail:0 skip:0 total:3"
        "# ferrix_string_helpers: pass:5 fail:0 skip:0 total:5"
        "# ferrix_bitmap: pass:4 fail:0 skip:0 total:4"
        "# ferrix_idr: pass:4 fail:0 skip:0 total:4"
        "# ferrix_find_bit: pass:4 fail:0 skip:0 total:4"
        "# ferrix_bitmap_str: pass:3 fail:0 skip:0 total:3"
        "# ferrix_hexdump: pass:3 fail:0 skip:0 total:3"
        "# ferrix_dec_and_lock: pass:2 fail:0 skip:0 total:2"
        "# ferrix_argv_split: pass:2 fail:0 skip:0 total:2"
        "# ferrix_bsearch: pass:2 fail:0 skip:0 total:2"
        "# ferrix_xarray: pass:7 fail:0 skip:0 total:7"
        "# ferrix_radix_tree: pass:3 fail:0 skip:0 total:3"
        "# ferrix_min_heap: pass:3 fail:0 skip:0 total:3"
        "# ferrix_memcat_p: pass:2 fail:0 skip:0 total:2"
        "# ferrix_check_signature: pass:2 fail:0 skip:0 total:2"
        "# ferrix_uuid: pass:2 fail:0 skip:0 total:2"
        "# ferrix_win_minmax: pass:2 fail:0 skip:0 total:2"
        "FERRIX-ABI-TEST: PASS"
        "FERRIX-NET: udhcpc rc=0"
        "FERRIX-NET: ping 10.0.2.2 rc=0"
        "FERRIX-TEST: /dev/vda ext4 mount ok"
        "FERRIX-TEST: /dev/vda write ok: ferrix write test"
        "FERRIX-TEST: rootfs smoke ok"
    )

    local failed=0
    for p in "${patterns[@]}"; do
        if ! grep -Fq "$p" "$log"; then
            echo "[$arch] MISSING: $p" >&2
            failed=1
        fi
    done

    if [ "$arch" = "x86_64" ]; then
        local bitrev_pat="# ferrix_bitrev: pass:2 fail:0 skip:0 total:2"
        if ! grep -Fq "$bitrev_pat" "$log"; then
            echo "[$arch] MISSING: $bitrev_pat" >&2
            failed=1
        fi
    fi
    if [ "$arch" = "aarch64" ]; then
        local hweight_pat="# ferrix_hweight: pass:2 fail:0 skip:0 total:2"
        if ! grep -Fq "$hweight_pat" "$log"; then
            echo "[$arch] MISSING: $hweight_pat" >&2
            failed=1
        fi
    fi

    if grep -Eq 'Kernel panic|Oops:|BUG:' "$log"; then
        echo "[$arch] kernel error pattern found" >&2
        failed=1
    fi

    if [ "$failed" -ne 0 ]; then
        return 1
    fi
    echo "[$arch] regression PASS ($log)"
}

run_x86() {
    local tmp_img log
    tmp_img="$(mktemp /tmp/ferrix-ext4-x86-XXXXXX.img)"
    cp "$EXT4_IMG" "$tmp_img"
    log="$OUT/v01-regress-x86_64.log"
    trap 'rm -f "$tmp_img"' RETURN

    set +e
    timeout 120 "$QEMU_X86" -machine q35 -m 1024 -smp 2 \
        -kernel "$X86_KERNEL" \
        -append "console=ttyS0 rdinit=/init ferrix.test=1 ferrix.abi.test=1 ferrix.net.test=1 ferrix.net.dhcp=1" \
        -drive "if=none,id=hd0,file=$tmp_img,format=raw" \
        -device virtio-blk-pci,drive=hd0 \
        -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
        -nographic -no-reboot > "$log" 2>&1
    local rc=$?
    set -e
    if [ "$rc" -ne 0 ] && [ "$rc" -ne 124 ]; then
        echo "[x86_64] QEMU failed rc=$rc" >&2
        return 1
    fi
    rm -f "$tmp_img"
    trap - RETURN
    check_log "$log" x86_64
}

run_arm() {
    local tmp_img log
    tmp_img="$(mktemp /tmp/ferrix-ext4-arm-XXXXXX.img)"
    cp "$EXT4_IMG" "$tmp_img"
    log="$OUT/v01-regress-aarch64.log"
    trap 'rm -f "$tmp_img"' RETURN

    set +e
    timeout 180 "$QEMU_ARM" -machine virt -cpu cortex-a72 -m 1024 \
        -kernel "$ARM_KERNEL" -initrd "$ARM_INITRD" \
        -append "console=ttyAMA0 rdinit=/init ferrix.test=1 ferrix.abi.test=1 ferrix.net.test=1 ferrix.net.dhcp=1" \
        -drive "if=none,id=hd0,file=$tmp_img,format=raw" \
        -device virtio-blk-pci,drive=hd0 \
        -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
        -nographic -no-reboot > "$log" 2>&1
    local rc=$?
    set -e
    if [ "$rc" -ne 0 ] && [ "$rc" -ne 124 ]; then
        echo "[aarch64] QEMU failed rc=$rc" >&2
        return 1
    fi
    rm -f "$tmp_img"
    trap - RETURN
    check_log "$log" aarch64
}

case "$MODE" in
    x86_64|x86)
        run_x86
        ;;
    aarch64|arm64|arm)
        run_arm
        ;;
    all)
        run_x86
        run_arm
        ;;
    *)
        echo "usage: $0 [all|x86_64|aarch64]" >&2
        exit 2
        ;;
esac
