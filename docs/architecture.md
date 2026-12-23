# FERRIX Architecture

## 方向

FERRIX 是一个早期实验项目：以 **Linux 7.4.0 上游源码树**为基座，在保留上游
C 实现作为默认值的前提下，探索渐进加入少量 Rust 组件；它不是从零重写整个内核，
也不声称替代 Linux。

- 上游代码在 `linux/` 中保持完整与可构建；
- Rust 实验以 Linux 自带 Rust 支持（`linux/rust/`）为基础；
- 每次只尝试替换一个边界清晰的叶子部分，保留 C 实现作为回退，直到 Rust 版本通过
  测试；
- 用户态 ABI 不破坏：syscall 号、结构布局、errno、信号、ELF 加载行为保持
  Linux 7.4 的语义；
- 许可证保持 GPL-2.0-only；上游版权与 SPDX 标识完整保留。

`kernel/` 是独立的 M0 启动原型，用于验证引导流程和裸机 Rust 工具链，不属于
Linux 衍生代码，也不承担最终内核职责。

## 仓库结构

```text
.
├── linux/              Linux 7.4.0 上游源码树
│   ├── arch/           x86、arm64 等架构代码
│   ├── rust/           Rust-for-Linux 支持与 kernel crate
│   ├── ferrix/         FERRIX Rust 模块（配置、骨架、后续重写）
│   ├── drivers/ fs/ mm/ kernel/ net/ ...
│   └── COPYING ...
├── kernel/             FERRIX M0 独立原型（x86_64 / aarch64 启动与串口）
├── xtask/              原型构建与 QEMU 启动工具
├── linker/             原型链接脚本
├── docs/               架构、ABI、许可证、路线图
├── COPYING, LICENSE, LICENSES/  GPL-2.0-only 与上游许可证文本
└── ATTRIBUTION.md      上游归属与修改声明
```

## 上游基线

- 版本：Linux 7.4.0（*Baby Opossum Posse*），来自 `linux-7.4.tar.xz`。
- `linux/` 当前保持上游原样；所有修改将在后续提交中加注并记录。
- 构建方式沿用上游：`make defconfig`、`make`（或 `make LLVM=1`，视工具链而定）。
- 上游已有 Rust 基础设施；FERRIX 的 Rust 代码遵循
  `linux/Documentation/rust/` 与 `linux/Documentation/process/` 的规则。

## Rust 实验策略

1. **基线先稳定**：在 QEMU 的 `x86_64` 与 `aarch64` 上构建并启动未修改的
   Linux 7.4，记录启动日志与测试命令。
2. **Rust 工具链接入**：确认该内核版本的 Rust 支持可用（编译器版本、`rust/`
   目录配置、`RUST`/`LLVM` 选项），跑通上游 Rust 示例。
3. **从叶子子系统开始**：优先重写接口清晰、可独立测试的模块，例如
   - `drivers/` 中的虚拟设备驱动（virtio-console、virtio-blk 等）；
   - 简单的文件系统或字符设备；
   - 内核库函数与数据结构（链表、锁、字符串、错误类型）。
4. **渐进替换核心**：调度、内存管理、VFS、网络协议栈等核心子系统留到最后；
   每个替换都放在 Kconfig 开关后面，保留 C 回退路径。
5. **ABI 不变**：任何重写都不得改变用户态可见的 ABI。详见
   [`linux-abi.md`](linux-abi.md)。

### 原型内核（`kernel/`）

M0 原型验证的内容：

- x86_64：Multiboot v1 扁平镜像（1 MiB 加载），32 位引导代码建立 2 MiB 恒等
  映射并进入长模式，再调用 Rust；COM1 串口输出。
- aarch64：QEMU `virt` 直接加载 ELF，EL1 入口设栈、清零 BSS，调用 Rust；
  PL011（`0x0900_0000`）输出。

后续可复用的小组件（串口、trap frame、早期页表、ELF 解析等）在需要时以
GPL-2.0-only 移入 Linux 树的 Rust 实现；原型本身保持精简，不扩展成第二套内核。

## 架构与安全原则

- 内核内 Rust 使用 `#![no_std]`，依赖 Linux 的 `kernel` crate；不使用 std。
- `unsafe` 仅限 FFI、硬件寄存器、页表与并发原语边界，并写明不变量。
- Rust 的类型系统用于减少 UAF、数据竞争和越界；但内核中的锁、引用计数、
  RCU 语义仍按 Linux 规则显式处理。
- 所有新增代码需通过对应架构的 QEMU 启动测试和子系统测试。
- 原型内核的 `unsafe` 边界同样按上述规则管理。

## 构建与验证

- 上游：在 `linux/` 中构建并通过 QEMU 启动 `bzImage` / `Image`。
- 原型：`cargo xtask build --arch all`；`cargo xtask run --arch x86_64|aarch64`
  验证串口问候。
- 后续：为 Rust 重写模块添加 KUnit 测试与用户态 ABI 回归测试。
