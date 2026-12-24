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
REL=$(cat /etc/alpine-release 2>/dev/null || /bin/busybox cat /etc/alpine-release 2>/dev/null || echo unknown)
ROOT_IS_VDA=0
if /bin/busybox grep -q '^/dev/vda / ' /proc/mounts 2>/dev/null; then
    ROOT_IS_VDA=1
fi

log_msg "FERRIX v0.1: init reached on $ARCH"
log_msg "FERRIX v0.1: rootfs Alpine $REL"

# Switch from the initramfs to an external ext4 root on /dev/vda.
# Append ferrix.root=/dev/vda to the kernel command line to enable this.
if [ "$ROOT_IS_VDA" = 0 ] && /bin/busybox grep -q 'ferrix.root=/dev/vda' /proc/cmdline 2>/dev/null; then
    log_msg "FERRIX v0.1: switching root to /dev/vda"
    mkdir -p /newroot
    if /bin/busybox mount -t ext4 /dev/vda /newroot 2>/dev/null; then
        mkdir -p /newroot/proc /newroot/sys /newroot/dev
        /bin/busybox mount --move /proc /newroot/proc 2>/dev/null || true
        /bin/busybox mount --move /sys /newroot/sys 2>/dev/null || true
        /bin/busybox mount --move /dev /newroot/dev 2>/dev/null || true
        exec /bin/busybox switch_root /newroot /init
    fi
    log_msg "FERRIX v0.1: switch_root to /dev/vda failed"
fi

# Network smoke path: append ferrix.net.test=1 (QEMU user net: gateway 10.0.2.2).
if /bin/busybox grep -q 'ferrix.net.test=1' /proc/cmdline 2>/dev/null; then
    log_msg "FERRIX-NET: configuring eth0"
    /bin/busybox ip link set eth0 up 2>/dev/null || /bin/busybox ifconfig eth0 up 2>/dev/null || true
    /bin/busybox ip addr add 10.0.2.15/24 dev eth0 2>/dev/null || /bin/busybox ifconfig eth0 10.0.2.15 netmask 255.255.255.0 2>/dev/null || true
    /bin/busybox ip route add default via 10.0.2.2 2>/dev/null || /bin/busybox route add default gw 10.0.2.2 2>/dev/null || true
    log_msg "FERRIX-NET: eth0 address 10.0.2.15/24, ping 10.0.2.2"
    /bin/busybox ping -c 3 -W 3 10.0.2.2
    PING_RC=$?
    log_msg "FERRIX-NET: ping 10.0.2.2 rc=$PING_RC"
fi

# Automated smoke path: append ferrix.test=1 to the kernel command line.
if /bin/busybox grep -q 'ferrix.test=1' /proc/cmdline 2>/dev/null; then
    if [ "$ROOT_IS_VDA" = 0 ]; then
        if [ -b /dev/vda ]; then
            mkdir -p /mnt
            if /bin/busybox mount -t ext4 /dev/vda /mnt 2>/dev/null; then
                log_msg "FERRIX-TEST: /dev/vda ext4 mount ok"
                if [ -r /mnt/etc/alpine-release ]; then
                    log_msg "FERRIX-TEST: /dev/vda alpine-release $(cat /mnt/etc/alpine-release)"
                fi
                if echo "ferrix write test" > /mnt/ferrix-write-test 2>/dev/null; then
                    log_msg "FERRIX-TEST: /dev/vda write ok: $(cat /mnt/ferrix-write-test)"
                    rm -f /mnt/ferrix-write-test
                else
                    log_msg "FERRIX-TEST: /dev/vda write failed"
                fi
                /bin/busybox sync 2>/dev/null || true
                /bin/busybox umount /mnt 2>/dev/null || true
            else
                log_msg "FERRIX-TEST: /dev/vda ext4 mount failed"
            fi
        else
            log_msg "FERRIX-TEST: /dev/vda not present"
        fi
    fi
    log_msg "FERRIX-TEST: rootfs smoke ok"
    /bin/busybox poweroff -f 2>/dev/null || reboot -f
fi

log_msg "FERRIX v0.1: starting shell"
exec /bin/sh -i
