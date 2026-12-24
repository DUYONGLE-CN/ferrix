# FERRIX 执行计划

本文把目标拆成可执行的任务顺序。原则：

- **Linux 7.4 C 核心作为稳定底座**，Rust 重写按“叶子 → 子系统 → 核心”推进；
- 每个替换项必须有 **Rust/C 二选一 Kconfig**，默认保留 C；
- 每个任务以可验证结果收尾：KUnit、QEMU 双架构启动、ABI 回归、文档与产物；
- 先交付 **v0.1 最小可用系统**，再做 **v1.0 日常可用发行版**；全 Rust 内核作为长期独立路线。

## 当前基线（已完成）

- 阶段 0–2：GPL-2.0-only、Linux 7.4 完整上游树、双架构基线启动、CONFIG_RUST 接入、Rust 代码约定与骨架。
- 阶段 3 已开始：`ferrix_dev` 字符设备、`lib/bcd.c` 与 `lib/memweight.c` 的 Rust 二选一替换、KUnit 双架构通过。
- 所有产物在 `build/`，日志在 `build/logs/`，规则见 `docs/rust-conventions.md`。
- **v0.1 进展**：V01-01 已完成（Alpine 3.25.1 最小 rootfs + init，双架构 QEMU 冒烟通过）；V01-02 已完成 x86_64 内嵌 rootfs 内核 + UEFI ESP/VMDK（OVMF 实测启动）与 aarch64 QEMU 启动脚本；V01-03 已完成 virtio 驱动注册/设备包装、单队列创建/删除与基本 virtqueue 操作，并双架构 QEMU probe（queue size=8）验证；V01-04 已完成最小 Rust virtio-console 输入/输出链路（双架构 chardev 收发问候与宿主输入）；V01-05 已完成 Rust virtio-blk 原始读链路，并进一步接入 blk-mq 注册 `/dev/vda`，双架构 QEMU 验证 ext4 读写挂载/写入以及 initramfs `switch_root` 到外部 ext4 根；V01-06 已完成 Rust virtio-net 最小 ARP 发送链路与 Ethernet netdev 注册/`eth0` 静态 IPv4 ping（KVec RX + virtqueue 中断回调 + RX/TX NAPI 与 GRO，TX 异步 cookie 回收），并双架构验证 DHCP（udhcpc）与 root 公钥 SSH 登录；TX 背压、多队列、offload、多 net_device 待补。V01-07 已完成静态 ABI smoke、本地双架构 QEMU 全量回归脚本（`scripts/v0.1-regress-qemu.sh`）与 CI 主机侧 ABI/脚本检查，完整内核 CI 待后续 runner 接入。V01-08 已完成 v0.1 发布产物打包（x86_64 UEFI ESP/VMDK/VMX、aarch64 Image+initrd、ext4 rootfs、校验和与 release notes）并发布 tag `v0.1`。hvc/tty 与 control queue/多端口、virtio-blk 异步 completion/多 tag 待补。详见 `docs/v0.1.md` 与 `docs/release-v0.1.md`。
- **v0.1 后主线（Rust 内核重写）**：R1-01 已完成 `lib/rbtree.c` 的 Rust 二选一替换（保留 C 默认回退），KUnit `ferrix_rbtree` 3/3 在 x86_64 `#49` / aarch64 `#21` 通过；R1-02 已完成 `lib/sort.c` 的 Rust 替换，KUnit `ferrix_sort` 3/3 在 x86_64 `#50` / aarch64 `#22` 通过；R1-03 已完成 `lib/list_sort.c` 的 Rust 稳定归并排序替换，KUnit `ferrix_list_sort` 3/3 在 x86_64 `#51` / aarch64 `#23` 通过；R1-04 已完成 `lib/ctype.c` 的 `_ctype[]` 表 Rust 替换，KUnit `ferrix_ctype` 2/2 在 x86_64 `#53` / aarch64 `#24` 通过；R1-05 已完成 `lib/string_helpers.c` 的 Rust 二选一替换（保留 C 回退，`FERRIX_RUST_STRING_HELPERS` 依赖 `!FORTIFY_SOURCE`），KUnit `ferrix_string_helpers` 5/5 在 x86_64 `#54` / aarch64 `#25` 通过；R1-06 已完成 `lib/bitmap.c` 的 Rust 替换，KUnit `ferrix_bitmap` 4/4 在 x86_64 `#57` / aarch64 `#26` 通过；R1-07 已完成 `lib/idr.c` 的 Rust 替换（IDR/IDA，基于 XArray/radix-tree 导出接口），KUnit `ferrix_idr` 4/4 在 x86_64 `#60` / aarch64 `#27` 通过；R1-08 已完成 `lib/find_bit.c` 的 Rust 替换（为后续 `lib/xarray.c` 位搜索依赖铺路），KUnit `ferrix_find_bit` 4/4 在 x86_64 `#61` / aarch64 `#28` 通过；R1-09 已完成 `lib/bitmap-str.c` 的 Rust 替换（位图十六进制/列表解析与格式化输出），KUnit `ferrix_bitmap_str` 3/3 在 x86_64 `#64` / aarch64 `#29` 通过；R1-10 已完成 `lib/hexdump.c` 的 Rust 替换，KUnit `ferrix_hexdump` 3/3 在 x86_64 `#65` / aarch64 `#30` 通过；R1-11 已完成 `lib/dec_and_lock.c` 的 Rust 替换，KUnit `ferrix_dec_and_lock` 2/2 在 x86_64 `#68` / aarch64 `#31` 通过；R1-12 已完成 `lib/bitrev.c` 的 Rust 表替换，x86_64 `#68` KUnit `ferrix_bitrev` 2/2 通过（aarch64 未启用 `GENERIC_BITREVERSE`，原 C 文件不构建）；R1-13/14/15 已完成 `lib/argv_split.c`、`lib/bsearch.c`、`lib/hweight.c` 的 Rust 替换，KUnit `ferrix_argv_split`/`ferrix_bsearch` 2/2 双架构通过，`ferrix_hweight` 2/2 在 aarch64 通过（x86_64 使用架构 hweight.S）；R1-16 已开始 XArray 分阶段 Rust 化：阶段 1/4 迁移 11/41 个导出符号（load/find/erase/marks/order/delete-node），KUnit `ferrix_xarray` 2/2 在 x86_64 `#71` / aarch64 `#33` 通过；R1-17 完成阶段 2/4，累计迁移 19/41 个导出符号（store/cmpxchg/insert/alloc/alloc_cyclic/find_after/extract 与 Rust 侧 `__xas_nomem` 重试/节点分配），KUnit `ferrix_xarray` 4/4 在 x86_64 `#72` / aarch64 `#34` 通过；R1-18 完成阶段 3/4 的核心只读/标记/遍历辅助迁移（累计 28/41 个导出符号），KUnit `ferrix_xarray` 5/5 在 x86_64 `#73` / aarch64 `#35` 通过；R1-19 完成阶段 3B（`xas_find`/`xas_find_marked`/`xas_find_conflict`，累计 31/41 个导出符号），KUnit `ferrix_xarray` 5/5 在 x86_64 `#74` / aarch64 `#36` 通过；R1-20 完成阶段 4A（`xas_store`/`xas_create_range`/`xas_destroy`/`xas_nomem` 及节点创建/扩容/收缩/释放私有逻辑，累计 35/41 个导出符号），KUnit `ferrix_xarray` 6/6 在 x86_64 `#76` / aarch64 `#37` 通过；R1-21 完成 XArray 最后 6 个导出符号（`xas_split_alloc`/`xas_split`/`xas_try_split_min_order`/`xas_try_split`/`xa_store_range`/`xa_destroy`），**41/41 导出符号全部 Rust 化**并在启用配置时跳过 `lib/xarray.o`，KUnit `ferrix_xarray` 7/7 在 x86_64 `#78` / aarch64 `#38` 通过；R1-22 完成 `lib/radix-tree.c` 的 Rust 全量替换（节点缓存/RCU 释放/每 CPU 预加载、插入/查找/替换/删除、tags/迭代器/gang lookup、`idr_preload`/`idr_get_free`/`idr_destroy` 与 `radix_tree_init`），启用 `FERRIX_RUST_RADIX_TREE` 时跳过 `lib/radix-tree.o`，KUnit `ferrix_radix_tree` 3/3（并经 Rust IDR `ferrix_idr` 4/4 覆盖其 IDR 路径）在 x86_64 `#83` / aarch64 `#40` 通过；R1-23 完成 `lib/min_heap.c` 的 Rust 替换（10 个 `__min_heap_*` 符号、堆调整/删除/替换与预分配存储布局），启用 `FERRIX_RUST_MIN_HEAP` 时跳过 `lib/min_heap.o`，KUnit `ferrix_min_heap` 3/3 在 x86_64 `#84` / aarch64 `#41` 通过；R1-24 完成 `lib/memcat_p.c` 与 `lib/check_signature.c` 的 Rust 替换（`__memcat_p` 指针数组合并与 `check_signature` MMIO 比较，启用配置时分别跳过 `memcat_p.o`/`check_signature.o`），KUnit `ferrix_memcat_p` 2/2、`ferrix_check_signature` 2/2 在 x86_64 `#85` / aarch64 `#42` 通过；R1-25 完成 `lib/uuid.c` 的 Rust 替换（null/index 全局符号、随机 UUID/GUID、格式校验与解析，启用时跳过 `lib/uuid.o`），KUnit `ferrix_uuid` 2/2 在 x86_64 `#86` / aarch64 `#43` 通过；R1-26 完成 `lib/win_minmax.c` 的 Rust 替换（`minmax_running_max`/`minmax_running_min` 与 subwindow 更新，启用时跳过 `lib/win_minmax.o`），KUnit `ferrix_win_minmax` 2/2 在 x86_64 `#87` / aarch64 `#44` 通过；全量 QEMU 回归通过；覆盖地图见 `docs/rust-coverage.md`。

## 工作流（每个任务 Definition of Done）

1. 写清目标、ABI 边界与验收命令；
2. 加 Kconfig 开关（默认 C）；
3. 在 `linux/ferrix/` 或目标子系统写 Rust 实现，导出需要给 C/模块的符号；
4. 加 KUnit/用户态测试；
5. 构建并启动 x86_64 + aarch64 QEMU，记录日志与产物；
6. 更新 `docs/modifications.md`、`docs/baseline.md`、`docs/roadmap.md`；
7. commit 并推送到 GitHub。

---

## 一、v0.1：最小可用系统

目标：x86_64 与 aarch64 的 QEMU/基础虚拟化环境能启动 FERRIX 内核、挂载可写 rootfs、进入 shell，具备网络和基础工具，发布源码包与镜像。

| 顺序 | 任务 | 依赖 | 验收 |
| --- | --- | --- | --- |
| V01-01 | 最小 rootfs 与 init：musl/busybox 或 Alpine minirootfs，`/init` 挂载 proc/sys/devtmpfs，起 shell | — | QEMU 中进入交互 shell |
| V01-02 | 统一启动与镜像脚本：initramfs + rootfs 镜像，QEMU x86_64/aarch64 一键启动，逐步过渡到 UEFI | V01-01 | 两架构从磁盘/initrd 启动并挂 rootfs |
| V01-03 | `rust/kernel` virtio 抽象：最小 virtqueue、设备发现/队列操作 | — | 抽象可编译，带 KUnit 或 QEMU 探针 |
| V01-04 | Rust virtio-console 驱动（`CONFIG_FERRIX_RUST_VIRTIO_CONSOLE`，默认 C） | V01-03 | 双架构 QEMU 控制台日志正常，KUnit/回归通过 |
| V01-05 | Rust virtio-blk 驱动 + 文件系统挂载（ext4/FAT，默认 C 回退） | V01-03、V01-01 | 可读写 rootfs 镜像文件 |
| V01-06 | Rust virtio-net 驱动 + 网络：DHCP/静态地址、ping、SSH | V01-03、V01-01 | 双架构网络可达，SSH 登录 shell |
| V01-07 | ABI/回归测试套件：KUnit + 静态 musl 用户态 + 核心 syscall 冒烟，接入 CI | V01-01..06 | CI 两架构全绿，日志归档 |
| V01-08 | 发布打包：可复现构建脚本、源码包、GPL 许可证/归因、安装文档、镜像产物 | V01-01..07 | GitHub tag `v0.1`，release 附源码与产物 |

**v0.1 完成标志**：`qemu` 一键启动两架构到 shell，virtio-blk 根文件系统可写，virtio-net 可连通并 SSH，KUnit/ABI 测试通过，源码包与许可证完整。

---

## 二、v1.0：日常可用发行版（先 headless/服务器，桌面另列）

策略：复用成熟 Linux 用户态生态（Alpine/musl 或 Debian 系），FERRIX 提供内核包与 Rust 组件；不重造用户态。

| 顺序 | 任务 | 依赖 | 验收 |
| --- | --- | --- | --- |
| V10-01 | 用户态基座：选定发行版基底、init（systemd/openrc/busybox）、包管理器与本地仓库 | v0.1 | 可安装/卸载软件包，重启保留状态 |
| V10-02 | 安装器与磁盘镜像：分区、rootfs、UEFI 引导项、首次启动配置 | V10-01 | x86_64/aarch64 镜像可安装并启动 |
| V10-03 | 真实硬件支持基线：x86_64 UEFI/ACPI/存储/网卡，选定 aarch64 板卡；固件与内核配置 | V10-02 | 硬件清单上常用机器可启动联网 |
| V10-04 | 存储、文件系统与更新：ext4/overlayfs/FAT、只读根 + 原子升级或 A/B 回滚 | V10-02 | 断电安全、升级失败可回滚 |
| V10-05 | 网络与远程管理：WiFi/有线固件、DHCP/DNS/防火墙、SSH、可选 WireGuard | V10-03 | 真实网卡可用，远程稳定连接 |
| V10-06 | 电源与安全：挂起/恢复、cpufreq/热管理、Secure Boot、加固与 CVE 跟踪、GPL 源码提供流程 | V10-03 | 目标硬件电源流程通过，安全清单归档 |
| V10-07 | 发布工程：CI/硬件测试矩阵、镜像构建、镜像站/仓库、安装文档与支持流程 | V10-01..06 | tag `v1.0`，发布包可复现 |
| V10-08（可选） | 桌面支线：DRM/KMS、Mesa、Wayland 合成器、输入/音频、GPU 固件 | V10-03 | 桌面环境可日常使用（不阻塞 headless v1.0） |

**v1.0 完成标志**：目标硬件清单上可安装、联网、包管理、更新与回滚、基本电源管理，具备安全与源码合规流程。

---

## 三、长期路线：整个内核 Rust 重写

这是独立于 v0.1/v1.0 的多年计划，不阻塞发版；按波次推进，每波都保留 C 回退与差分测试。

| 波次 | 内容 | 验收 |
| --- | --- | --- |
| R0 | 基础设施：Rust 抽象覆盖清单、ABI/性能/模糊测试、上游同步与评审流程 | 每个候选子系统有测试基线 |
| R1 | 叶子驱动/库：virtio、char、misc、简单总线驱动、CRC/字符串/数据结构等 | 批量 Kconfig 二选一，回归全绿 |
| R2 | 总线与中等子系统：PCI、USB、block、net 驱动、crypto、追踪/调试 | 选定子系统 Rust 版本达到行为与性能等价 |
| R3 | 核心子系统：VFS/文件系统、网络协议栈、调度器、内存管理、锁/RCU | 差分测试 + 性能对比 + ABI 不变 |
| R4 | 架构/启动/电源/虚拟化：x86_64、aarch64 启动路径与平台支持 | 关键平台无 C 实现也可启动 |
| R5 | 收敛：移除 C 回退，完整硬件覆盖与长期维护 | “整个内核由 Rust 实现”的发布标准 |

**近期优先队列（下一步就做）**：

1. V01-01 最小 rootfs + init；
2. V01-02 QEMU 双架构启动与镜像脚本；
3. V01-03 `rust/kernel` virtio 抽象；
4. V01-04 Rust virtio-console；
5. V01-05 Rust virtio-blk + 可写 rootfs；
6. V01-06 Rust virtio-net + SSH；
7. V01-07 ABI/KUnit 回归套件；
8. V01-08 发布 `v0.1`。

之后进入 V10 系列（日常发行版），同时并行 R0/R1 的叶子替换。
