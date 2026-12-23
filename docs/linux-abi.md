# FERRIX 与 Linux ABI

FERRIX 以 Linux 7.4.0 为基座，syscall ABI 与用户态接口直接继承自上游。本文件
用于记录 ABI 边界，确保 Rust 重写不会破坏兼容性。

## 兼容层级

1. **L1 内核 syscall ABI**：syscall 号、参数寄存器、返回值、errno、结构体布局、
   auxv、TLS、信号语义。
2. **L2 静态 ELF**：静态链接的 Linux 用户态程序（如 musl 静态二进制）可直接运行。
3. **L3 动态链接**：musl 与 glibc 动态链接器、`/lib/ld-musl-*.so.1`、
   `/lib64/ld-linux-*.so.*`、最小 `/proc` 与 `/dev`。
4. **L4 常用用户态**：busybox、shell 与 coreutils；不追求完整发行版。

## 两套架构的 ABI 差异

| 项目 | x86_64 | aarch64 |
| --- | --- | --- |
| syscall 指令 | `syscall` / `sysret` | `svc #0` |
| syscall 号寄存器 | `rax` | `x8` |
| 参数寄存器 | `rdi, rsi, rdx, r10, r8, r9` | `x0, x1, x2, x3, x4, x5` |
| 返回值 | `rax`（负值表示 `-errno`） | `x0`（负值表示 `-errno`） |
| TLS 设置 | `arch_prctl(ARCH_SET_FS)` 设置 FS 基址 | `clone` 传入的 tls 参数写入 `TPIDR_EL0` |
| 页大小 | 4 KiB（上游默认） | 4 KiB / 16 KiB（按内核配置） |

两条 ABI 各自的 syscall 号表、错误码、信号编号、`struct stat` 等布局以 Linux
7.4 上游源码与 `linux-raw-sys`（MIT OR Apache-2.0，按 MIT 选项兼容 GPL-2.0）为准。

## 用户态入口状态

- 进入用户态：x86_64 使用 `iretq` 返回 ring 3；aarch64 使用 `eret` 返回 EL0。
- 初始进程栈：`argc`、`argv[]`、`NULL`、`envp[]`、`NULL`、辅助向量（`AT_*`
  键值对），最后以 `AT_NULL` 结束；栈指针 16 字节对齐。
- ELF 加载：支持 `ET_EXEC` 与 `ET_DYN`（PIE）；动态链接器从 PT_INTERP 指定路径
  加载。常见路径：
  - x86_64：`/lib64/ld-linux-x86-64.so.2`、`/lib/ld-musl-x86_64.so.1`
  - aarch64：`/lib/ld-linux-aarch64.so.1`、`/lib/ld-musl-aarch64.so.1`

## `uname`

为兼容用户态检查，`uname(2)` 的 `sysname` 返回 `Linux`，`machine` 返回
`x86_64` 或 `aarch64`。`release` 字段保留内核版本信息；产品品牌通过其他方式展示，
不改变 ABI。

## 最小 `/proc` 与 `/dev`

- `/proc/self/exe`（readlink 指向可执行文件）
- `/proc/self/maps`、`/proc/self/stat`（基础字段）
- `/proc/self/auxv`（可选）
- `/dev/null`、`/dev/zero`、`/dev/urandom`、`/dev/console`

## 系统调用范围（按需推进）

第一批（静态程序启动必需）：

- 内存：`mmap`、`munmap`、`mprotect`、`mremap`、`brk`
- 进程：`execve`、`exit`、`exit_group`、`clone`、`wait4`
- 文件：`openat`、`close`、`read`、`write`、`readv`、`writev`、`lseek`、
  `newfstatat`、`statx`、`readlinkat`、`getdents64`、`getcwd`、`ioctl`
- 其他：`arch_prctl`、`set_tid_address`、`set_robust_list`、`prlimit64`、
  `getrandom`、`futex`、`rseq`、`uname`、`clock_gettime`、`nanosleep`、
  `rt_sigaction`、`rt_sigprocmask`、`rt_sigreturn`、`sigaltstack`

说明：Linux 内核已实现这些调用；本清单用于核对 Rust 重写是否保持行为，
以及在未来做 ABI 回归测试时确定覆盖面。`clone3`、`openat2` 等新接口保持
上游行为，不在重写中改变语义。

## 测试策略

- 同一测试二进制在真实 Linux 7.4 与 FERRIX 下运行，比较输出、退出码与 strace。
- 使用 musl 静态工具链构建最小测试程序；动态链接测试使用 musl 后再覆盖 glibc。
- busybox、libc-test、LTP 等只作为测试资产，按其各自许可证使用，不并入内核。
- 任何 Rust 子系统替换都需通过对应的 ABI 回归测试。
