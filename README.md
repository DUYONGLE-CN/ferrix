# FERRIX

FERRIX 是一个基于 Linux 内核的 Rust 化操作系统内核项目。

- **上游基座**：Linux 7.4.0（源码位于 [`linux/`](linux/)），逐步用 Rust 重写内核子系统；
- **目标架构**：`x86_64` 与 `aarch64`；
- **用户态兼容**：保持 Linux 二进制 ABI 兼容；
- **许可证**：**GPL-2.0-only**（见 [`COPYING`](COPYING) 与 [`LICENSES/`](LICENSES/)）。

> FERRIX is based on the Linux kernel. Linux is a registered trademark of Linus
> Torvalds. FERRIX is an independent project and is not affiliated with or
> endorsed by the Linux Foundation or Linus Torvalds.

## 当前状态

- 上游基座：`linux/` 为 Linux 7.4.0（*Baby Opossum Posse*）源码树，版权与许可证声明完整保留。
- **阶段 1 已完成**：未修改的 Linux 7.4.0 基线在 QEMU `x86_64` 与 `aarch64` 上构建并启动，
  到达静态 init（`Linux 7.4.0`、`FERRIX-BASELINE: userspace init reached (pid=1)`）。
- **阶段 2 已接入**：`CONFIG_RUST=y` 在两架构构建通过，QEMU 启动日志中执行了
  `rust_minimal` 与 `rust_print` 两个上游 Rust 示例 initcall；`linux/ferrix/`
  中的 FERRIX 最小 Rust 模块 `ferrix_hello` 也在两架构启动时打印
  `FERRIX Rust module loaded`。
- **阶段 3 已开始**：第一个 FERRIX 叶子驱动 `ferrix_dev` 以 Rust 实现 misc
  字符设备 `/dev/ferrix`（read/write + ioctl），在两架构 QEMU 中通过用户态测试
  （`FERRIX-DEV: test passed`）；首批 C/Rust 可切换叶子库 `lib/bcd.c` 与
  `lib/memweight.c` 的 Rust 实现（`CONFIG_FERRIX_RUST_BCD` /
  `CONFIG_FERRIX_RUST_MEMWEIGHT`，默认 C）通过 KUnit 测试
  （`ferrix_bcd`、`ferrix_memweight` 均 `pass:2 fail:0`）。
- **v0.1 进展**：最小 Alpine 3.25.1 rootfs 与 init 双架构 QEMU 通过；x86_64
  UEFI/VMware 可引导镜像（`build/v0.1/x86_64-gui/`）通过 OVMF 启动；`rust/kernel`
  virtio 最小抽象与 `ferrix_virtio_probe` 探针驱动在 x86_64/aarch64 QEMU 上通过
  （`device=4 vendor=0x1af4`、`queue size=8`），单队列创建/释放与基础 virtqueue 操作已可用；
  `ferrix_virtio_console` 最小输入/输出链路在双架构 QEMU 上通过： virtconsole chardev 收到
  `FERRIX virtio-console: hello from Rust`，宿主 stdin 输入也在驱动回调中打印收到；
  `ferrix_virtio_blk` 最小原始读链路在双架构 QEMU 读取 ext4 镜像 sector 2 并得到
  `ext4_magic=0xef53`（hvc/tty、control queue、blk-mq 磁盘注册待补）。
- 启动原型：`kernel/` 是一个独立的最小 `#![no_std]` Rust 内核原型，已在 QEMU 的
  `x86_64` 与 `aarch64` 上通过串口输出启动问候（M0）。它用于验证引导与 Rust
  裸机工具链，正式的 Rust 子系统重写将在 Linux 源码树内进行。
- 详细构建与验证记录见 [`docs/baseline.md`](docs/baseline.md)、[`docs/v0.1.md`](docs/v0.1.md)；路线图与设计见
  [`docs/roadmap.md`](docs/roadmap.md)、[`docs/execution-plan.md`](docs/execution-plan.md) 与 [`docs/architecture.md`](docs/architecture.md)。

## 仓库布局

| 路径 | 说明 |
| --- | --- |
| `linux/` | Linux 7.4.0 上游源码树（GPL-2.0-only，保留原始版权与 SPDX 标识） |
| `kernel/` | FERRIX 独立 M0 Rust 启动原型（GPL-2.0-only） |
| `xtask/` | 构建与 QEMU 启动工具 |
| `linker/` | 原型内核链接脚本 |
| `docs/` | 架构、ABI、许可证、路线图文档 |
| `COPYING`、`LICENSES/` | GPL-2.0-only 及 Linux 上游许可证文本 |
| `ATTRIBUTION.md` | 上游归属与修改声明 |

## 构建与运行

### 上游 Linux 基座

依赖标准 Linux 内核构建环境（GCC/Clang、GNU make、flex、bison、bc、OpenSSL
开发包等）。在 `linux/` 目录按上游文档构建：

```sh
make defconfig
make -j"$(nproc)"
```

### Rust 启动原型（M0）

依赖：

- Rust stable（`rust-toolchain.toml` 指定了 `x86_64-unknown-none` 与
  `aarch64-unknown-none` 两个 target）；
- GNU `objcopy`（x86_64 扁平 Multiboot 镜像）；
- QEMU：`qemu-system-x86_64` 与 `qemu-system-aarch64`。

```sh
cargo xtask build --arch x86_64
cargo xtask build --arch aarch64

cargo xtask run --arch x86_64
cargo xtask run --arch aarch64
```

`run` 会启动 QEMU 并把串口接到终端，按 `Ctrl+C` 退出。可用环境变量
`QEMU_X86_64` / `QEMU_AARCH64` / `OBJCOPY` 指定工具路径。

预期输出：

```text
FERRIX kernel 0.0.1 [x86_64]
M0: booted, serial online, nothing else yet.
```

## 文档

- [`docs/baseline.md`](docs/baseline.md)
- [`docs/v0.1.md`](docs/v0.1.md)
- [`docs/execution-plan.md`](docs/execution-plan.md)
- [`docs/architecture.md`](docs/architecture.md)
- [`docs/linux-abi.md`](docs/linux-abi.md)
- [`docs/licensing.md`](docs/licensing.md)
- [`docs/roadmap.md`](docs/roadmap.md)
- [`ATTRIBUTION.md`](ATTRIBUTION.md)

## 许可证

除非文件内另有说明：

- `linux/` 下的 Linux 源码保留其原始许可证与版权声明，整体为 GPL-2.0-only，
  部分 UAPI 文件带 `Linux-syscall-note` 例外；
- FERRIX 自有代码（`kernel/`、`xtask/` 等）以 **GPL-2.0-only** 发布。

完整条款见 [`COPYING`](COPYING) 与 [`LICENSES/`](LICENSES/)。
