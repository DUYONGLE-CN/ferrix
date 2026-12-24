// SPDX-License-Identifier: GPL-2.0-only
/*
 * FERRIX v0.1 userspace ABI smoke test.
 *
 * Exercises a small set of Linux syscall-ABI sensitive paths and prints
 * machine-readable results. Intended to run as a static binary inside the
 * guest (and can also be run on the host for a sanity check).
 */

#define _GNU_SOURCE

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int failures;

static void result(int ok, const char *name)
{
	if (ok) {
		printf("FERRIX-ABI: %s ok\n", name);
	} else {
		printf("FERRIX-ABI: %s FAIL\n", name);
		failures++;
	}
}

static void test_uname(void)
{
	struct utsname u;

	if (uname(&u) == 0) {
		result(strcmp(u.sysname, "Linux") == 0, "uname.sysname");
		printf("FERRIX-ABI: uname.machine=%s release=%s\n",
		       u.machine, u.release);
	} else {
		result(0, "uname");
	}
}

static void test_syscalls(void)
{
	char rnd[16];
	long tid;
	pid_t pid;

	pid = getpid();
	result(pid > 0 && (pid_t)syscall(SYS_getpid) == pid, "getpid");
	result(getppid() >= 0 &&
	       (pid_t)syscall(SYS_getppid) == getppid(), "getppid");
	tid = syscall(SYS_gettid);
	result(tid > 0, "gettid");
	result(getrandom(rnd, sizeof(rnd), 0) == (ssize_t)sizeof(rnd),
	       "getrandom");
}

static void test_file_io(void)
{
	char path[128];
	char buf[64];
	char read_buf[64];
	struct stat st;
	int fd;
	ssize_t n;
	const char *payload = "ferrix-abi-smoke";
	size_t payload_len = strlen(payload);

	snprintf(path, sizeof(path), "/tmp/ferrix-abi-%ld", (long)getpid());

	fd = open(path, O_CREAT | O_RDWR | O_TRUNC, 0600);
	result(fd >= 0, "open.create");
	if (fd < 0)
		return;

	n = write(fd, payload, payload_len);
	result(n == (ssize_t)payload_len, "write");
	result(lseek(fd, 0, SEEK_SET) == 0, "lseek");
	memset(read_buf, 0, sizeof(read_buf));
	n = read(fd, read_buf, sizeof(read_buf));
	result(n == (ssize_t)payload_len &&
	       memcmp(read_buf, payload, payload_len) == 0, "read");
	result(fsync(fd) == 0, "fsync");
	result(fstat(fd, &st) == 0 && st.st_size == (off_t)payload_len,
	       "fstat");
	close(fd);

	result(stat(path, &st) == 0 && st.st_size == (off_t)payload_len,
	       "stat");
	result(unlink(path) == 0, "unlink");

	errno = 0;
	fd = open("/tmp/ferrix-no-such-file", O_RDONLY);
	result(fd < 0 && errno == ENOENT, "open.enoent");
	if (fd >= 0)
		close(fd);

	/* Exercise a small pipe + fork + wait4 round-trip. */
	int pfd[2];
	pid_t child;
	int status = 0;

	result(pipe(pfd) == 0, "pipe");
	if (access("/proc/self/status", R_OK) == 0) {
		fd = open("/proc/self/status", O_RDONLY);
		result(fd >= 0, "proc.open");
		if (fd >= 0)
			close(fd);
	} else {
		printf("FERRIX-ABI: proc.open skipped\n");
	}

	child = fork();
	if (child == 0) {
		ssize_t wn;

		close(pfd[0]);
		wn = write(pfd[1], "fork-ok", 7);
		close(pfd[1]);
		_exit(wn == 7 ? 0 : 1);
	}
	result(child > 0, "fork");
	if (child > 0) {
		ssize_t rn;

		close(pfd[1]);
		memset(buf, 0, sizeof(buf));
		rn = read(pfd[0], buf, sizeof(buf));
		close(pfd[0]);
		waitpid(child, &status, 0);
		result(rn == 7 && memcmp(buf, "fork-ok", 7) == 0,
		       "pipe.fork.read");
		result(WIFEXITED(status) && WEXITSTATUS(status) == 0,
		       "waitpid");
	} else {
		close(pfd[0]);
		close(pfd[1]);
	}
}

static void test_memory_and_time(void)
{
	void *mem;
	struct timespec ts;
	int fd;

	mem = mmap(NULL, 4096, PROT_READ | PROT_WRITE,
		   MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	result(mem != MAP_FAILED, "mmap");
	if (mem != MAP_FAILED) {
		((volatile char *)mem)[0] = 'A';
		result(((volatile char *)mem)[0] == 'A', "mmap.rw");
		munmap(mem, 4096);
	}

	result(clock_gettime(CLOCK_MONOTONIC, &ts) == 0 && ts.tv_sec >= 0,
	       "clock_gettime");

	fd = socket(AF_INET, SOCK_DGRAM, 0);
	result(fd >= 0, "socket");
	if (fd >= 0)
		close(fd);
}

int main(void)
{
	struct utsname u;

	printf("FERRIX-ABI-TEST: start\n");
	printf("FERRIX-ABI: sizeof(off_t)=%zu sizeof(time_t)=%zu "
	       "sizeof(struct stat)=%zu\n",
	       sizeof(off_t), sizeof(time_t), sizeof(struct stat));

	test_uname();
	test_syscalls();
	test_file_io();
	test_memory_and_time();

	if (uname(&u) == 0)
		printf("FERRIX-ABI: arch=%s\n", u.machine);

	if (failures == 0) {
		printf("FERRIX-ABI-TEST: PASS\n");
		return 0;
	}
	printf("FERRIX-ABI-TEST: FAIL count=%d\n", failures);
	return 1;
}
