# FERRIX 许可证与合规策略

## 1. 项目许可证

FERRIX 以 **GPL-2.0-only** 发布，并基于 Linux 内核：

- `LICENSE` / `COPYING`：GPL-2.0 全文（放在根目录便于 GitHub 自动识别许可证）。
- `linux/COPYING`：Linux 上游的许可声明（GPL-2.0 WITH Linux-syscall-note，针对特定 UAPI 文件）。
- `LICENSES/`：Linux 上游随源码携带的全部许可证与例外文本，包含
  `LICENSES/preferred/GPL-2.0` 与 `LICENSES/exceptions/Linux-syscall-note`。
- `linux/`：Linux 7.4.0 上游源码树，保留每个文件的原始版权与 SPDX 标识。
- FERRIX 自有文件（`kernel/`、`xtask/` 等）：SPDX 标识为 `GPL-2.0-only`。

Linux 内核的许可证是 GPL 第 2 版（only），不能重新按 MIT、Apache 或 GPLv3 发布。
FERRIX 作为衍生作品，整体必须按 GPL-2.0 分发。

## 2. GPL-2.0 分发义务清单

向他人分发 FERRIX 内核（源码或二进制）时：

1. 提供完整的 GPL-2.0 条款（`COPYING`/`LICENSE`、`LICENSES/preferred/GPL-2.0`）以及
   Linux-syscall-note 和其他适用的许可证文本。
2. 保留所有原版权声明、作者信息与 SPDX 标识；对修改过的文件加注显著的
   “已修改”声明和修改日期（GPLv2 §2(a)）。
3. 分发二进制时，同时提供完整的对应源码（包括控制编译与安装的脚本），
   或按 GPLv2 §3 提供有效的书面获取方式。仅给一个仓库首页链接不等于自动
   满足该义务，最稳妥的是随发布物附带与二进制完全对应的源码包。
4. 不得对 GPL-2.0 授予的权利附加额外限制（GPLv2 §6），不得用 DRM/签名等方式
   阻止用户运行修改后的内核（注意：GPLv2 没有 GPLv3 的安装信息要求，但附加
   限制本身仍受 §6 约束）。
5. 整个衍生内核按 GPL-2.0 授权，不能再整体换成 MIT/Apache 等许可。

## 3. 来源与归属

- 上游 Linux 代码：保留原有版权与许可，`linux/` 目录内文件不做许可证改写。
- FERRIX 原创代码：以 `GPL-2.0-only` 发布；当前包括 M0 原型内核和构建工具。
- 贡献者：通过 DCO 1.1 `Signed-off-by` 表示同意以 GPL-2.0-only 授权，不收 CLA，
  贡献者保留版权。
- 修改 Linux 源码时，必须保留原文件头并加注修改日期；使用 git 历史记录改动是
  最清楚的方式。

对外描述使用事实性措辞，例如：

> FERRIX is based on the Linux kernel. Linux is a registered trademark of
> Linus Torvalds. FERRIX is an independent project and is not affiliated with
> or endorsed by the Linux Foundation or Linus Torvalds.

不要把产品命名为 “Linux”，不要使用 Linux logo，不要暗示 Linus Torvalds 或
Linux Foundation 的背书。`uname -s` 返回 `Linux` 属于 ABI 兼容行为。

## 4. 依赖许可证策略

`deny.toml` 的允许列表：`GPL-2.0-only`、`MIT`、`BSD-2-Clause`、`BSD-3-Clause`、
`ISC`、`Zlib`、`0BSD`、`Unicode-3.0`。

- **Apache-2.0-only 不可用于 GPLv2 内核**（与 GPLv2 不兼容）。双许可
  `MIT OR Apache-2.0` 的 crate 通过 MIT 选项使用，因此允许。
- 避免 LGPL（静态链接进内核会带来重新链接等额外义务）和 GPLv3-only。
- 新增 crate 前运行 `cargo deny check licenses`；需要例外时在提交中说明理由。
- 内核树内 Rust 代码使用 Linux 自带的 `rust/kernel` 抽象（GPL-2.0），遵循
  上游规则。

## 5. 工具、固件与测试资产

- rustc/LLVM、GNU binutils（`objcopy`）、QEMU、GDB 等只是构建与测试工具，
  其自身许可证不改变内核产物的许可证。
- 测试用用户态程序（busybox、glibc/musl 测试套件、LTP 等）按其自身许可证单独
  使用，不并入内核源码；分发包含它们的测试镜像时，按各自许可证提供源码或
  获取方式。
- 厂商固件与微码不打包进仓库，由用户或系统按厂商许可提供；如确需分发，保留
  其原始许可声明。

## 6. 历史说明

在切换至路线 B 之前，FERRIX 原型曾计划使用 `MIT OR Apache-2.0`。自本提交起，
内核及原型统一改为 `GPL-2.0-only`，根目录的 MIT/Apache 许可证文件已移除；
任何已发布的历史版本仍按其发布时的许可证处理。
