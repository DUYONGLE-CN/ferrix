# FERRIX 路线图

## 阶段 0：法务与上游基线（已完成）

- [x] 选择路线 B：FERRIX 基于 Linux 内核。
- [x] 根目录改为 GPL-2.0-only：`LICENSE`/`COPYING` 为 GPL-2.0 全文，`LICENSES/` 来自 Linux 7.4.0，`linux/COPYING` 保留上游声明。
- [x] FERRIX 自有代码 SPDX 改为 `GPL-2.0-only`。
- [x] 解压 `linux-7.4.tar.xz` 到 `linux/`，保留全部版权与许可证声明。
- [x] 编写归属声明 `ATTRIBUTION.md` 与合规文档。
- [x] M0 独立原型在 QEMU `x86_64` / `aarch64` 上通过串口输出。

## 阶段 1：上游 Linux 可构建、可启动（已完成）

- [x] 在开发环境安装内核构建依赖。
- [x] `x86_64`：`make defconfig && make -j`，QEMU 启动 `bzImage` 并到达用户态
  （`Linux 7.4.0`、`FERRIX-BASELINE: userspace init reached (pid=1)`）。
- [x] `aarch64`：`ARCH=arm64 make defconfig && make -j`，QEMU 启动 `Image` 并到达用户态
  （`Linux 7.4.0`、`FERRIX-BASELINE: userspace init reached (pid=1)`）。
- [x] 固化 QEMU 启动命令到 `scripts/run-linux-qemu.sh`，日志与产物记录在
  `docs/baseline.md`、`build/`。

## 阶段 2：Rust 支持接入

- [x] 确认 Linux 7.4 的 Rust 工具链要求（rustc 1.100.1、bindgen 0.73.2、
  libclang 18、rust-src）。两架构 `make rustavailable` 均通过。
- [x] 打开 `CONFIG_RUST`，构建上游 Rust 示例（`CONFIG_SAMPLE_RUST_MINIMAL=y`、
  `CONFIG_SAMPLE_RUST_PRINT=y`）并在 QEMU `x86_64` / `aarch64` 中看到
  `rust_minimal: Rust minimal sample (init)` 与
  `rust_print: Rust printing macros sample (init)`。
- [x] 在 `linux/ferrix/` 建立 FERRIX Rust 代码约定与最小模块骨架：
  `ferrix_hello.rs`、GPL-2.0-only SPDX、`kernel` crate 使用规范、测试方式
  （见 `docs/rust-conventions.md`）。

## 阶段 3：叶子子系统 Rust 实验替换（进行中）

- [x] 第一个 FERRIX 叶子驱动：`linux/ferrix/ferrix_dev.rs`（misc 字符设备
  `/dev/ferrix`，ioctl + read/write），QEMU `x86_64` 与 `aarch64` 用户态测试通过
  （`FERRIX-DEV: test passed`）。
- [x] 选择可替换的 C 叶子子系统：`lib/bcd.c`（`_bcd2bin`/`_bin2bcd`）；
  `virtio-console` 暂缺 Rust virtio 抽象，延后。
  `CONFIG_FERRIX_RUST_BCD` 在 Rust 实现（`linux/ferrix/ferrix_bcd.rs`）与 C 实现
  （`linux/lib/bcd.c`）之间二选一，默认 N（保留 C）。
- [x] 编写 Rust KUnit 测试 `ferrix_bcd`；QEMU `x86_64` 与 `aarch64` 均输出
  `ok 1 bcd_known_values`、`ok 2 bcd_roundtrip_0_to_99`，`pass:2 fail:0`。
- [x] 第二个 C/Rust 可切换叶子库：`lib/memweight.c` 的 Rust 实现
  （`CONFIG_FERRIX_RUST_MEMWEIGHT`，默认 C）；KUnit `ferrix_memweight` 两架构
  `pass:2 fail:0`。
- [x] 验证 C 符号导出（`bcd_exports.c`、`memweight_exports.c`、`EXPORT_SYMBOL`）与对象选择：开启时
  `lib/built-in.a` 不含 `bcd.o`/`memweight.o`，关闭时仍编译原 C 对象。
- [x] 记录改动文件、修改日期与作者归属（见 `docs/modifications.md`）。

## 阶段 4：核心子系统渐进替换

- [ ] 文件系统、网络协议栈中边界清晰的组件。
- [ ] 调度器/内存管理仅在有完整测试与回退方案后考虑。
- [ ] 每步保持用户态 ABI 回归测试通过；保持性能不倒退。
- [ ] 对外发布时附带对应源码包与 GPL 许可证文本。

## 阶段 5：发布与生态

- [ ] 发布 FERRIX 内核源码包与可复现构建脚本。
- [ ] 提供 QEMU 一键测试环境。
- [ ] 维护 ABI 兼容矩阵与测试报告。

## 原型内核线（独立于 Linux 基座）

- [x] M0：x86_64 Multiboot 扁平镜像 / aarch64 ELF 启动，串口问候。
- [ ] M1（原型）：异常与定时器中断。
- [ ] M2（原型）：页帧分配与堆。
- [ ] 说明：原型线用于验证裸机 Rust 技巧与实验，不承担“基于 Linux”的主线职责。
