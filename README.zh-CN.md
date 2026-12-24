# FERRIX

FERRIX 是一个**处于早期实验阶段的 Linux 7.4.0 分支**，通过 Linux 已有的机制（Rust-for-Linux、Kconfig、KUnit）探索渐进加入少量 Rust 组件。

它**不是**从零编写的 Rust 内核，也没有声称替代 Linux。

> Linux 是 Linus Torvalds 的注册商标。FERRIX 是独立项目，与 Linux 基金会或 Linus Torvalds 没有隶属或背书关系。

English version: [`README.md`](README.md)

## 当前状态（早期实验）

仓库目前包含：

- `linux/`：Linux 7.4.0 上游源码树，保留全部原始版权与许可证声明。只修改了少量文件，记录在 [`docs/modifications.md`](docs/modifications.md)。
- `linux/ferrix/`：一个很小的 FERRIX 实验层，以 Rust 编写；可切换的组件保留原 C 实现为默认值。
- `kernel/`：一个独立的最小 `#![no_std]` 启动原型，只用于探索裸机 Rust 工具链。
- `docs/`：可复现的构建记录、ABI 记录、许可证记录与路线图。

**绝大部分代码仍然是 Linux 上游 C 代码。** FERRIX 自己编写的代码目前只有几百行 Rust。这里没有任何生产级保证，也不做性能、安全或完整性声明；请预期会有粗糙之处和故障。

## 目前验证过的内容

以下内容都在 QEMU `x86_64` 与 `aarch64` 上测试过：

- `CONFIG_RUST=y` 可以构建并运行上游 Rust 示例。
- `ferrix_hello`：最小 Rust 模块。
- `ferrix_dev`：小型字符设备 `/dev/ferrix`，支持 read/write 与 ioctl。
- `lib/bcd.c`、`lib/memweight.c`、`lib/ctype.c`、`lib/rbtree.c`、`lib/sort.c`、
  `lib/list_sort.c`、`lib/string_helpers.c`、`lib/bitmap.c`、`lib/bitmap-str.c`、`lib/hexdump.c`、`lib/dec_and_lock.c`、`lib/bitrev.c`、`lib/argv_split.c`、`lib/bsearch.c`、`lib/hweight.c`、`lib/idr.c` 与 `lib/find_bit.c` 的 Rust 替换实现，通过 Kconfig 选择、带 KUnit 测试
  （默认仍为 C；`lib/bitrev.c`/`lib/hweight.c` 仅在对应通用配置下生效）。
  另 `lib/xarray.c` 在启用 `FERRIX_RUST_XARRAY` 时由 Rust 完整替换：全部 41/41 个导出符号已 Rust 化且跳过 `lib/xarray.o`（KUnit `ferrix_xarray` 7/7）；`lib/radix-tree.c` 在启用 `FERRIX_RUST_RADIX_TREE` 时也由 Rust 完整替换（节点预加载、legacy radix-tree API、tags/迭代器和 IDR 依赖路径，跳过 `lib/radix-tree.o`，KUnit `ferrix_radix_tree` 3/3）；`lib/min_heap.c` 在启用 `FERRIX_RUST_MIN_HEAP` 时由 Rust 替换（10 个 `__min_heap_*` 操作，跳过 `lib/min_heap.o`，KUnit `ferrix_min_heap` 3/3）；`lib/memcat_p.c` 与 `lib/check_signature.c` 分别由 `FERRIX_RUST_MEMCAT_P`/`FERRIX_RUST_CHECK_SIGNATURE` 切换（KUnit `ferrix_memcat_p` 2/2、`ferrix_check_signature` 2/2）；`lib/uuid.c` 在启用 `FERRIX_RUST_UUID` 时由 Rust 替换（UUID/GUID 随机生成、校验与解析，跳过 `lib/uuid.o`，KUnit `ferrix_uuid` 2/2）；`lib/win_minmax.c` 在启用 `FERRIX_RUST_WIN_MINMAX` 时由 Rust 替换（窗口 min/max 追踪器，跳过 `lib/win_minmax.o`，KUnit `ferrix_win_minmax` 2/2）。
- 最小 `rust/kernel` virtio 抽象与 `virtio-rng` 探针驱动。
- 最小 Rust `virtio-console` 输入/输出链路（通过 QEMU virtconsole chardev）。
- 通过 blk-mq 注册为 `/dev/vda` 的 Rust `virtio-blk` 驱动，支持同步读写；其上的
  ext4 可读写挂载，并可由 initramfs 通过 `switch_root` 切换为根文件系统。
- Rust `virtio-net` 驱动，注册 Ethernet net_device（`eth0`），通过 virtqueue 中断
  回调接入 RX/TX NAPI 与 GRO 跑通 ping（QEMU user 网络验证），并验证通过 `udhcpc`
  获取 DHCP 地址以及 OpenSSH root 公钥登录（早期原始 ARP 发送、延迟工作轮询与同步
  TX 版本保留在历史与日志中）。

- 静态用户态 ABI 冒烟测试（`tests/ferrix-abi-smoke.c`）与 QEMU 回归脚本
  （`scripts/v0.1-regress-qemu.sh`），覆盖双架构 KUnit、ABI、DHCP/ping、
  ext4 读写与 rootfs 冒烟。

具体命令、内核构建编号与日志在 [`docs/baseline.md`](docs/baseline.md) 与 [`docs/v0.1.md`](docs/v0.1.md)。

## 这不是什么

- 不是 Linux 的完整 Rust 重写。
- 不是官方支持的 Linux 分支或 Linux 发行版。
- 不是生产级、未经安全加固、未做性能调优的实验项目。
- 与 Linux 内核社区、Linux 基金会或 Linus Torvalds 没有隶属或背书关系。

## 仓库布局

| 路径 | 说明 |
| --- | --- |
| `linux/` | Linux 7.4.0 上游源码树（GPL-2.0-only；保留原始版权与 SPDX 标识） |
| `linux/ferrix/` | 小型 FERRIX Rust 实验模块与 C/Rust 可切换组件 |
| `kernel/` | 独立的最小 M0 启动原型（GPL-2.0-only） |
| `xtask/` | 原型的构建与 QEMU 辅助工具 |
| `linker/` | 原型的链接脚本 |
| `docs/` | 构建记录、ABI、许可证与路线图文档 |
| `COPYING`、`LICENSE`、`LICENSES/` | GPL-2.0-only 与上游许可证文本 |
| `ATTRIBUTION.md` | 上游归属与修改记录 |

## 构建与测试

内核使用 `linux/` 中的标准 Linux 构建系统（具体配置与命令见 `docs/baseline.md`）。独立原型使用 `cargo xtask` 构建。

目前的实验都在 QEMU 下运行；已验证的配置与命令见 `docs/baseline.md`、`docs/v0.1.md`。

## 许可证与归属

- FERRIX 自有代码以 **GPL-2.0-only** 发布。
- `linux/` 保留 Linux 7.4.0 上游代码的原始许可证与版权声明；见 `COPYING`、`LICENSE`、`LICENSES/`。
- 上游归属与修改记录见 [`ATTRIBUTION.md`](ATTRIBUTION.md)。

## 发布

首个实验性 v0.1 产物与验证说明见 [`docs/release-v0.1.md`](docs/release-v0.1.md)。
这些是用于 QEMU/VMware 的测试镜像，不是生产发行版。

## 参与贡献

这是一个学习和研究性质的项目，欢迎反馈、纠正和小范围改动。请先阅读 [`CONTRIBUTING.md`](CONTRIBUTING.md)（DCO 签署，不收 CLA）。如果发现兼容性、许可证或归属问题，请直接开 issue——我们更愿意修好，而不是争论。

感谢所有 Linux 内核贡献者；没有他们的工作，这个实验不可能存在。
