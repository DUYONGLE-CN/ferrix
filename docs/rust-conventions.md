# FERRIX Rust 代码约定

适用于 `linux/ferrix/` 下的 FERRIX 自有 Rust 代码，以及后续向 Linux 子系统
提交的 Rust 重写代码。

## 许可与文件头

- 每个新文件首行加 `// SPDX-License-Identifier: GPL-2.0-only`（汇编/C 使用对应
  注释语法）。
- 内核模块的 `module!` 宏中 `license: "GPL"`，与内核 GPL-2.0-only 一致。
- 修改 Linux 上游文件时：保留原文件头与 SPDX，在修改处附近加注
  `FERRIX: ... (modified YYYY-MM-DD)`，并登记到 `docs/modifications.md`。

## 目录与 Kconfig

- FERRIX 自有代码放在 `linux/ferrix/`；每个新模块在 `linux/ferrix/Kconfig`
  增加符号，在 `linux/ferrix/Makefile` 增加 `obj-$(CONFIG_...) += ...o`。
- 顶层 `Kconfig` 通过 `source "ferrix/Kconfig"` 引入，`Kbuild` 通过
  `obj-$(CONFIG_FERRIX) += ferrix/` 纳入构建。
- 配置符号以 `FERRIX_` 为前缀；可选的验证模块优先做成 tristate，默认 N。

## Rust 代码规范

- 使用 `#![no_std]` 内核环境；只通过 `kernel` crate 使用内核 API，例如
  `use kernel::prelude::*;`。
- 错误返回 `kernel::error::Result<T>`；不要在内核路径 `unwrap()`/`expect()`。
- 日志使用 `pr_info!`、`pr_err!`、`dev_err!` 等内核宏，信息要带模块上下文。
- 可变共享状态用内核提供的锁（`Mutex`、`SpinLock` 等），遵守 Linux 的锁序与
  中断上下文规则；原子上下文禁止睡眠。
- `unsafe` 仅用于 FFI、寄存器、页表等边界，并用 `// SAFETY:` 说明不变量。
- 不引入 `std`，不新增无必要的第三方 crate；依赖必须是 GPL-2.0 兼容许可
  （见 `deny.toml`）。
- 模块 `init` 保持简短，失败时返回错误而不是 panic。

## 测试与验证

- 新模块至少在 QEMU `x86_64` 与 `aarch64` 上完成构建和启动验证。
- 能在 boot 阶段验证的模块使用 `=y` 构建，检查串口日志中的预期 printk。
- 能作为模块验证的路径使用 `=m` 构建并确认生成 `.ko`。
- 有能力时补充 KUnit 测试；对用户态可见行为保持 Linux ABI 不变。

## 当前示例

- `linux/ferrix/ferrix_hello.rs`：最小模块骨架。
  - `CONFIG_FERRIX=y`、`CONFIG_FERRIX_HELLO=y`（内置）或 `=m`（模块名
    `ferrix_hello`）；内置启动时串口应出现
    `ferrix_hello: FERRIX Rust module loaded`。
- `linux/ferrix/ferrix_bcd.rs`：`lib/bcd.c` 的 Rust 替换实现
  （`CONFIG_FERRIX_RUST_BCD`，默认 N 走 C；Y 时排除 `lib/bcd.o`）。
  - 通过 `#[no_mangle] pub extern "C"` 导出 `_bcd2bin`/`_bin2bcd`；
  - `bcd_exports.c` 提供 `EXPORT_SYMBOL`，保持模块可见性；
  - Rust KUnit 测试套件 `ferrix_bcd` 含 `bcd_known_values`、
    `bcd_roundtrip_0_to_99` 两个用例。
- `linux/ferrix/ferrix_memweight.rs`：`lib/memweight.c` 的 Rust 替换实现
  （`CONFIG_FERRIX_RUST_MEMWEIGHT`，默认 N 走 C）；`memweight_exports.c` 提供
  `EXPORT_SYMBOL(memweight)`，KUnit 套件 `ferrix_memweight`。
- `linux/ferrix/ferrix_dev.rs`：第一个叶子驱动，misc 字符设备 `/dev/ferrix`。
  - `CONFIG_FERRIX_DEV=y`；支持 read/write 与 ioctl
    （`_IO('F',0x80)`、`_IOR('F',0x81,int)`、`_IOW('F',0x82,int)`）；
  - 启动日志出现 `ferrix_dev: FERRIX char device initialising`，用户态测试
    输出 `FERRIX-DEV: test passed`。
