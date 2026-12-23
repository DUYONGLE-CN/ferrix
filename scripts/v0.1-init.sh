#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
# FERRIX v0.1 minimal rootfs init (runs as PID 1 from initramfs/rootfs).

export PATH=/sbin:/bin:/usr/sbin:/usr/bin

mkdir -p /proc /sys /dev
/bin/busybox mount -t proc proc /proc 2>/dev/null || true
/bin/busybox mount -t sysfs sysfs /sys 2>/dev/null || true
/bin/busybox mount -t devtmpfs devtmpfs /dev 2>/dev/null || true

# Keep a console node available even if devtmpfs did not provide one.
if [ ! -e /dev/console ]; then
    /bin/busybox mknod /dev/console c 5 1 2>/dev/null || true
fi

log_msg() {
    echo "$*"
    if [ -e /dev/ttyS0 ]; then
        echo "$*" > /dev/ttyS0 2>/dev/null || true
    fi
}

ARCH=$(/bin/busybox uname -m)
REL=$(cat /etc/alpine-release 2>/dev/null || echo unknown)

log_msg "FERRIX v0.1: init reached on $ARCH"
log_msg "FERRIX v0.1: rootfs Alpine $REL"

# Automated smoke path: append ferrix.test=1 to the kernel command line.
if /bin/busybox grep -q 'ferrix.test=1' /proc/cmdline 2>/dev/null; then
    log_msg "FERRIX-TEST: rootfs smoke ok"
    /bin/busybox poweroff -f 2>/dev/null || reboot -f
fi

log_msg "FERRIX v0.1: starting shell"
exec /bin/sh -i
