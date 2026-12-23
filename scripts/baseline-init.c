// SPDX-License-Identifier: GPL-2.0-only
/*
 * Minimal init for the FERRIX Linux 7.4 baseline boot test.
 * Prints proof that userspace was reached, then powers the machine off.
 */
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/reboot.h>
#include <sys/stat.h>
#include <sys/utsname.h>
#include <unistd.h>

#define FERRIX_IOC_HELLO _IO('F', 0x80)
#define FERRIX_IOC_GET_VALUE _IOR('F', 0x81, int)
#define FERRIX_IOC_SET_VALUE _IOW('F', 0x82, int)

static void ferrix_dev_test(void)
{
    int fd = open("/dev/ferrix", O_RDWR);
    if (fd < 0) {
        if (errno != ENOENT)
            printf("FERRIX-DEV: open failed: %s\n", strerror(errno));
        return;
    }

    int value = -1;
    int new_value = 0x12345678;
    int got = 0;
    char buf[64] = {0};
    const char *msg = "hello ferrix";
    ssize_t nw, nr;

    if (ioctl(fd, FERRIX_IOC_HELLO, 0) < 0 ||
        ioctl(fd, FERRIX_IOC_GET_VALUE, &value) < 0 ||
        ioctl(fd, FERRIX_IOC_SET_VALUE, &new_value) < 0 ||
        ioctl(fd, FERRIX_IOC_GET_VALUE, &got) < 0) {
        printf("FERRIX-DEV: ioctl failed: %s\n", strerror(errno));
        close(fd);
        return;
    }

    nw = write(fd, msg, strlen(msg));
    lseek(fd, 0, SEEK_SET);
    nr = read(fd, buf, sizeof(buf) - 1);

    printf("FERRIX-DEV: initial=%d set=%d got=%d\n", value, new_value, got);
    printf("FERRIX-DEV: write=%zd read=%zd data=\"%s\"\n", nw, nr, buf);

    if (value == 0 && got == new_value &&
        nw == (ssize_t)strlen(msg) && nr == nw && strcmp(buf, msg) == 0)
        printf("FERRIX-DEV: test passed\n");
    else
        printf("FERRIX-DEV: test FAILED\n");

    close(fd);
}

int main(void)
{
    setvbuf(stdout, NULL, _IONBF, 0);

    mkdir("/proc", 0555);
    (void)mount("proc", "/proc", "proc", 0, NULL);
    mkdir("/dev", 0755);
    (void)mount("devtmpfs", "/dev", "devtmpfs", 0, NULL);

    struct utsname u;
    if (uname(&u) == 0)
        printf("FERRIX-BASELINE: uname: %s %s %s\n", u.sysname, u.release, u.machine);

    printf("FERRIX-BASELINE: userspace init reached (pid=%d)\n", (int)getpid());
    ferrix_dev_test();
    fflush(stdout);
    sync();
    /* Give the serial console time to drain before powering off. */
    sleep(1);
    reboot(RB_POWER_OFF);

    for (;;)
        pause();
}
