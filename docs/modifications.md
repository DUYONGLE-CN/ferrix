# FERRIX 对 Linux 7.4 上游树的修改记录

上游版本：Linux 7.4.0（*Baby Opossum Posse*）。

所有修改均遵守 GPL-2.0 §2(a)：保留原有版权与 SPDX 头，在修改处标注修改
说明与日期。本文件随修改持续更新。

| 日期 | 文件/目录 | 修改 | 原因 |
| --- | --- | --- | --- |
| 2026-12-23 | `linux/Kconfig` | 增加 `source "ferrix/Kconfig"` | 引入 FERRIX 配置菜单 |
| 2026-12-23 | `linux/Kbuild` | 增加 `obj-$(CONFIG_FERRIX) += ferrix/` | 构建 FERRIX Rust 模块目录 |
| 2026-12-23 | `linux/lib/Makefile` | 增加 `ifneq ($(CONFIG_FERRIX_RUST_BCD),y)` / `ifneq ($(CONFIG_FERRIX_RUST_MEMWEIGHT),y)` 条件，开启时跳过对应 C 对象 | 允许 Rust 实现替换 C `lib/bcd.c`、`lib/memweight.c` |
| 2026-12-23 | `linux/rust/bindings/bindings_helper.h` | 增加 `linux/virtio.h`、`linux/virtio_config.h` | V01-03：virtio bindgen 绑定 |
| 2026-12-23 | `linux/rust/kernel/lib.rs` | 在 `CONFIG_VIRTIO` 下导出 `virtio` 模块 | V01-03：virtio Rust 抽象 |
| 2026-12-23 | `linux/rust/kernel/virtio.rs` | 新增最小 virtio 驱动注册与设备包装 | V01-03：virtio Rust 抽象 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_probe.rs` | 新增 virtio-rng 探针驱动 | V01-03：QEMU 探针验证 |
| 2026-12-23 | `linux/rust/helpers/virtio.c`、`helpers.c` | 新增 virtio find_vqs/del_vqs/device_ready/has_feature C helper | V01-03：virtqueue 层 |
| 2026-12-23 | `linux/rust/kernel/virtio.rs` | 增加 `find_one_vq`、`del_vqs`、`device_ready`、`has_feature`、`VirtQueue` 基础操作 | V01-03：virtqueue 层 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_probe.rs` | 探针增加队列创建/释放/ready，打印 queue size | V01-03：QEMU 队列验证 |
| 2026-12-23 | `linux/drivers/char/Makefile` | `CONFIG_FERRIX_RUST_VIRTIO_CONSOLE=y` 时跳过 C `virtio_console.o` | V01-04：Rust/C virtio-console 二选一 |
| 2026-12-23 | `linux/rust/helpers/virtio.c`、`rust/kernel/virtio.rs` | 新增 `find_two_vqs` 与 `add_outbuf_single`（Flags） | V01-04：virtio-console 队列与数据通路 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_console.rs` | 新增最小 Rust virtio-console 驱动 | V01-04：virtio-console 输出链路 |
| 2026-12-23 | `linux/rust/kernel/virtio.rs` | 新增 `VirtQueue::add_inbuf_single()` | V01-04：virtio-console 输入路径 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_console.rs` | 增加输入缓冲提交与 `input_callback` 接收 | V01-04：virtio-console 输入路径 |
| 2026-12-23 | `linux/drivers/block/Makefile` | `CONFIG_FERRIX_RUST_VIRTIO_BLK=y` 时跳过 C `virtio_blk.o` | V01-05：Rust/C virtio-blk 二选一 |
| 2026-12-23 | `linux/rust/helpers/virtio.c`、`scatterlist.c` | 新增 `virtio_config_get`、`sg_set_buf` helper | V01-05：virtio-blk 配置读取与 scatterlist |
| 2026-12-23 | `linux/rust/kernel/virtio.rs` | 新增 `config_get`、`add_sgs`、`get_buf` | V01-05：virtio-blk 请求提交 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_blk.rs` | 新增最小 Rust virtio-blk 驱动（原始读请求） | V01-05：virtio-blk 数据通路 |
| 2026-12-23 | `linux/drivers/net/Makefile` | `CONFIG_FERRIX_RUST_VIRTIO_NET=y` 时跳过 C `virtio_net.o` | V01-06：Rust/C virtio-net 二选一 |
| 2026-12-23 | `linux/rust/kernel/virtio.rs` | `config_get` 按 1/2/4/8 字节分段，兼容 virtio-pci modern | V01-06：virtio-net MAC 读取修复 |
| 2026-12-23 | `linux/ferrix/ferrix_virtio_net.rs` | 新增最小 Rust virtio-net 驱动（ARP TX） | V01-06：virtio-net 数据通路 |
| 2026-12-24 | `linux/rust/helpers/blk.c` | 新增 `blk_rq_op`、`blk_rq_sector`、`blk_rq_bytes`、`blk_rq_nr_phys_segments`、`blk_rq_map_sg` helper | V01-05：Rust blk-mq 请求访问 |
| 2026-12-24 | `linux/rust/kernel/block/mq/request.rs` | 新增 `end_err` 与请求 op/sector/bytes/segment/map_sg 访问方法 | V01-05：Rust blk-mq 请求处理 |
| 2026-12-24 | `linux/rust/kernel/virtio.rs` | 为 `VirtQueue` 增加 `Send`/`Sync` 实现 | V01-05：在 blk-mq 队列数据中共享 virtqueue |
| 2026-12-24 | `linux/rust/kernel/block/mq/gen_disk.rs` | `GenDiskBuilder` 增加 `max_segments()` 设置 | V01-05：将驱动 scatterlist 上限传递给块层 |
| 2026-12-24 | `linux/ferrix/ferrix_virtio_blk.rs` | 实现 `block::mq::Operations`，注册 `GenDisk` `/dev/vda`，同步处理 read/write/flush | V01-05：Rust virtio-blk 接入 blk-mq（可挂载 ext4） |
| 2026-12-24 | `linux/ferrix/Kconfig` | 更新 `FERRIX_RUST_VIRTIO_BLK` 帮助文字并增加 `depends on BLOCK` | V01-05：反映 blk-mq 驱动状态 |
| 2026-12-24 | `linux/rust/helpers/net.c`、`helpers.c` | 新增 netdev/skb/NAPI 相关 C helpers 并纳入 helpers 编译 | V01-06：Rust virtio-net netdev、NAPI 与 skb 路径 |
| 2026-12-24 | `linux/rust/bindings/bindings_helper.h` | 增加 `etherdevice.h`、`netdevice.h`、`skbuff.h` | V01-06：net_device 绑定 |
| 2026-12-24 | `linux/rust/kernel/net/dev.rs`、`net/mod.rs` | 新增最小 `net::dev::Device` 抽象并导出 | V01-06：Rust netdev 注册 |
| 2026-12-24 | `linux/rust/helpers/virtio.c` | 新增 `virtio_get_drvdata` helper（避免占用 virtio-pci 使用的 `vq->priv`） | V01-06：RX/TX virtqueue 回调定位驱动数据 |
| 2026-12-24 | `linux/rust/kernel/virtio.rs` | 新增 `VirtQueue::add_outbuf_single_with_data()` | V01-06：TX 异步完成 cookie |
| 2026-12-24 | `linux/ferrix/ferrix_virtio_net.rs` | 注册 Ethernet netdev、RX/TX 中断回调 + NAPI/GRO、KVec 连续 RX 缓冲、异步 TX 包回收与 ping 支持 | V01-06：Rust virtio-net 网络栈接入（RX/TX NAPI） |
| 2026-12-24 | `linux/ferrix/Kconfig` | 更新 `FERRIX_RUST_VIRTIO_NET` 帮助文字并增加 `depends on NET` | V01-06：反映 netdev 驱动状态 |
| 2026-12-23 | `linux/ferrix/` | 新增 `Kconfig`、`Makefile`、`ferrix_hello.rs`、`ferrix_dev.rs`、`ferrix_bcd.rs`、`bcd_exports.c`、`ferrix_memweight.rs`、`memweight_exports.c`、`ferrix_virtio_probe.rs`、`ferrix_virtio_console.rs`、`ferrix_virtio_blk.rs`、`ferrix_virtio_net.rs` | 阶段 2/3：FERRIX Rust 骨架模块、字符设备与库/驱动 |

| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_RBTREE=y` 时跳过 C `rbtree.o` | 主线 R1-01：`lib/rbtree.c` Rust 二选一替换 |
| 2026-12-24 | `linux/rust/helpers/rbtree.c` | 新增 `rb_write_left/right/root` 与 RCU 版本 helpers（`WRITE_ONCE`/`rcu_assign_pointer`） | R1-01：保持 rbtree 写屏障/RCU 语义 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_RBTREE`（默认 N）并编译 `ferrix_rbtree.o`、`rbtree_exports.o` | R1-01：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_rbtree.rs` | 新增 `lib/rbtree.c` 的 Rust 实现（插入/删除/遍历/替换/RCU/linked）与 KUnit `ferrix_rbtree` | R1-01：核心数据结构 Rust 化 |
| 2026-12-24 | `linux/ferrix/rbtree_exports.c` | 导出 `rb_insert_color`/`rb_erase`/`__rb_insert_augmented`/`__rb_erase_color`/遍历与替换符号 | R1-01：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_SORT=y` 时跳过 C `sort.o` | R1-02：`lib/sort.c` Rust 二选一替换 |
| 2026-12-24 | `linux/rust/helpers/sort.c`、`helpers.c` | 新增 `cond_resched` helper 并纳入 helpers 编译 | R1-02：atomic/nonatomic 调度语义 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_SORT`（默认 N）并编译 `ferrix_sort.o`、`sort_exports.o` | R1-02：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_sort.rs` | 新增 `sort`/`sort_r`/`sort_nonatomic`/`sort_r_nonatomic` Rust 实现与 KUnit `ferrix_sort` | R1-02：核心排序算法 Rust 化 |
| 2026-12-24 | `linux/ferrix/sort_exports.c` | 导出四个 sort 接口符号 | R1-02：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_LIST_SORT=y` 时跳过 C `list_sort.o` | R1-03：`lib/list_sort.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_LIST_SORT`（默认 N）并编译 `ferrix_list_sort.o`、`list_sort_exports.o` | R1-03：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_list_sort.rs` | 新增稳定链表归并排序 Rust 实现与 KUnit `ferrix_list_sort` | R1-03：链表排序 Rust 化 |
| 2026-12-24 | `linux/ferrix/list_sort_exports.c` | 导出 `list_sort` 符号 | R1-03：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_CTYPE=y` 时跳过 C `ctype.o` | R1-04：`lib/ctype.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_CTYPE`（默认 N）并编译 `ferrix_ctype.o`、`ctype_exports.o` | R1-04：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_ctype.rs` | 新增 `_ctype[]` Rust 常量表与 KUnit `ferrix_ctype` | R1-04：字符分类表 Rust 化 |
| 2026-12-24 | `linux/ferrix/ctype_exports.c` | 导出 `_ctype` 符号 | R1-04：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_STRING_HELPERS=y` 时跳过 C `string_helpers.o` | R1-05：`lib/string_helpers.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_STRING_HELPERS`（默认 N，依赖 `!FORTIFY_SOURCE`）并编译 `ferrix_string_helpers.o`、`string_helpers_exports.o` | R1-05：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_string_helpers.rs` | 新增 `lib/string_helpers.c` 的 Rust 实现（`string_get_size`、`parse_int_array*`、`string_unescape`、`string_escape_mem`、引号/数组/去空白/比较/替换/补齐辅助）与 KUnit `ferrix_string_helpers` | R1-05：字符串辅助函数 Rust 化 |
| 2026-12-24 | `linux/ferrix/string_helpers_exports.c` | 导出全部原 `lib/string_helpers.c` 导出符号（GPL/非 GPL 原样） | R1-05：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_BITMAP=y` 时跳过 C `bitmap.o` | R1-06：`lib/bitmap.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_BITMAP`（默认 N）并编译 `ferrix_bitmap.o`、`bitmap_exports.o` | R1-06：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_bitmap.rs` | 新增 `lib/bitmap.c` 的 Rust 实现（比较/组合/移位/裁剪/权重/区间设置/零区查找/remap/onto/fold/分配与 u32-u64 数组转换）与 KUnit `ferrix_bitmap` | R1-06：通用位图操作 Rust 化 |
| 2026-12-24 | `linux/ferrix/bitmap_exports.c` | 导出全部原 `lib/bitmap.c` 导出符号（含 64/32 位数组转换分支与 GPL devm 符号） | R1-06：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_IDR=y` 时跳过 C `idr.o` | R1-07：`lib/idr.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_IDR`（默认 N）并编译 `ferrix_idr.o`、`idr_exports.o` | R1-07：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_idr.rs` | 新增 `lib/idr.c` 的 Rust 实现（IDR 分配/查找/替换/遍历/循环分配，IDA 范围分配/查找/释放/销毁；通过 XArray/radix-tree 导出接口）与 KUnit `ferrix_idr` | R1-07：IDR/IDA 分配器 Rust 化 |
| 2026-12-24 | `linux/ferrix/idr_exports.c` | 导出全部原 `lib/idr.c` 导出符号，并提供 xa 锁/初始化 C helper | R1-07：保持原导出 ABI 与 XArray 锁语义 |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_FIND_BIT=y` 时跳过 C `find_bit.o` | R1-08：`lib/find_bit.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_FIND_BIT`（默认 N）并编译 `ferrix_find_bit.o`、`find_bit_exports.o` | R1-08：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_find_bit.rs` | 新增 `lib/find_bit.c` 的 Rust 实现（first/next/last/nth 位搜索、AND/ANDNOT/OR/三路组合、clump8、随机置位查找与 big-endian LE 变体）与 KUnit `ferrix_find_bit` | R1-08：位搜索基础实现 Rust 化 |
| 2026-12-24 | `linux/ferrix/find_bit_exports.c` | 导出全部原 `lib/find_bit.c` 导出符号（含 big-endian 条件导出） | R1-08：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_BITMAP_STR=y` 时跳过 C `bitmap-str.o` | R1-09：`lib/bitmap-str.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_BITMAP_STR`（默认 N）并编译 `ferrix_bitmap_str.o`、`bitmap_str_exports.o` | R1-09：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_bitmap_str.rs` | 新增 `lib/bitmap-str.c` 的 Rust 实现（十六进制位图解析、十进制列表/区间/分组解析、用户副本封装、bitmask/list 格式化输出与偏移读取）与 KUnit `ferrix_bitmap_str` | R1-09：位图字符串解析与格式化 Rust 化 |
| 2026-12-24 | `linux/ferrix/bitmap_str_exports.c` | 导出全部原 `lib/bitmap-str.c` 导出符号 | R1-09：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_HEXDUMP=y` 时跳过 C `hexdump.o` | R1-10：`lib/hexdump.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_HEXDUMP`（默认 N）并编译 `ferrix_hexdump.o`、`hexdump_exports.o` | R1-10：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_hexdump.rs` | 新增 `lib/hexdump.c` 的 Rust 实现（`hex_asc`/`hex_asc_upper`、`hex_to_bin`、`hex2bin`、`bin2hex`、`hex_dump_to_buffer`、`print_hex_dump`）与 KUnit `ferrix_hexdump` | R1-10：十六进制转换与十六进制转储 Rust 化 |
| 2026-12-24 | `linux/ferrix/hexdump_exports.c` | 导出原 `lib/hexdump.c` 全部导出数据/函数符号 | R1-10：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_DEC_AND_LOCK=y` 时跳过 C `dec_and_lock.o` | R1-11：`lib/dec_and_lock.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_DEC_AND_LOCK`（默认 N）并编译 `ferrix_dec_and_lock.o`、`dec_and_lock_exports.o` | R1-11：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_dec_and_lock.rs` | 新增 `lib/dec_and_lock.c` 的 Rust 实现（spinlock/raw_spinlock 的 dec-and-lock 与 irqsave 变体）与 KUnit `ferrix_dec_and_lock` | R1-11：原子递减加锁辅助 Rust 化 |
| 2026-12-24 | `linux/ferrix/dec_and_lock_exports.c` | 导出原 `lib/dec_and_lock.c` 全部符号，并提供 atomics/spinlock C helper | R1-11：保持原导出 ABI 与锁语义 |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_BITREV=y` 时跳过 C `bitrev.o`（保留 `GENERIC_BITREVERSE` 依赖） | R1-12：`lib/bitrev.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_BITREV`（默认 N，依赖 `GENERIC_BITREVERSE`）并编译 `ferrix_bitrev.o`、`bitrev_exports.o` | R1-12：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_bitrev.rs` | 新增编译期生成的 `byte_rev_table[256]` Rust 表与 KUnit `ferrix_bitrev` | R1-12：字节反转查找表 Rust 化 |
| 2026-12-24 | `linux/ferrix/bitrev_exports.c` | 导出 `byte_rev_table`（GPL） | R1-12：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_ARGV_SPLIT=y` 时跳过 C `argv_split.o` | R1-13：`lib/argv_split.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_ARGV_SPLIT`（默认 N）并编译 `ferrix_argv_split.o`、`argv_split_exports.o` | R1-13：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_argv_split.rs` | 新增 `lib/argv_split.c` 的 Rust 实现与 KUnit `ferrix_argv_split` | R1-13：argv 拆分辅助 Rust 化 |
| 2026-12-24 | `linux/ferrix/argv_split_exports.c` | 导出 `argv_split`/`argv_free` | R1-13：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_BSEARCH=y` 时跳过 C `bsearch.o` | R1-14：`lib/bsearch.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_BSEARCH`（默认 N）并编译 `ferrix_bsearch.o`、`bsearch_exports.o` | R1-14：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_bsearch.rs` | 新增 `lib/bsearch.c` 的 Rust 实现与 KUnit `ferrix_bsearch` | R1-14：通用二分查找 Rust 化 |
| 2026-12-24 | `linux/ferrix/bsearch_exports.c` | 导出 `bsearch` | R1-14：保持原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_HWEIGHT=y` 时跳过 C `hweight.o`（保留 `GENERIC_HWEIGHT` 依赖） | R1-15：`lib/hweight.c` Rust 二选一替换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_HWEIGHT`（默认 N，依赖 `GENERIC_HWEIGHT`）并编译 `ferrix_hweight.o`、`hweight_exports.o` | R1-15：Rust/C 二选一与导出符号 |
| 2026-12-24 | `linux/ferrix/ferrix_hweight.rs` | 新增 `lib/hweight.c` 的 8/16/32/64 位软件 Hamming 权重实现与 KUnit `ferrix_hweight` | R1-15：软件 hweight Rust 化 |
| 2026-12-24 | `linux/ferrix/hweight_exports.c` | 导出 4 个 `__sw_hweight*` 符号 | R1-15：保持原导出 ABI |
| 2026-12-24 | `linux/lib/xarray.c` | 用 `#ifndef CONFIG_FERRIX_RUST_XARRAY` 包住阶段 1 已迁移函数（`xa_load`、`__xa_erase`、`xa_erase`、`__xa_set_mark`、`__xa_clear_mark`、`xa_set_mark`、`xa_clear_mark`、`xa_find`、`xas_get_order`、`xa_get_order`、`xa_delete_node`）及其 `EXPORT_SYMBOL` | R1-16：XArray 公共 API 分阶段 Rust 化，配置关闭时原 C 不变 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_XARRAY`（默认 N，依赖 `XARRAY_MULTI`）并编译 `ferrix_xarray.o`、`xarray_exports.o`；不跳过 C `xarray.o`（低层 `xas_*` 仍由 C 提供） | R1-16：XArray 阶段 1/4 二选一 |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 新增 XArray 阶段 1 Rust 实现（load/find/erase/marks/order/delete-node）与 KUnit `ferrix_xarray` | R1-16：XArray 公共 wrapper Rust 化 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 导出阶段 1 迁移符号，并提供 xa lock/unlock、RCU、xa_init_flags C helper | R1-16：保持导出 ABI 与锁/RCU/初始化语义 |
| 2026-12-24 | `linux/lib/xarray.c` | 阶段 2/4 增加 `#ifndef CONFIG_FERRIX_RUST_XARRAY` 包住 `__xas_nomem`、`__xa_store`、`xa_store`、`__xa_cmpxchg`、`__xa_cmpxchg_raw`、`__xa_insert`、`__xa_alloc`、`__xa_alloc_cyclic`、`xas_sibling`、`xas_extract_present/marked`、`xa_find_after`、`xa_extract` 及导出 | R1-17：XArray 存储/分配/提取包装 API 迁移到 Rust |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 增加阶段 2 Rust 实现（`__xa_store`/`xa_store`/`__xa_cmpxchg`/`__xa_insert`/`__xa_alloc`/`__xa_alloc_cyclic`/`xa_find_after`/`xa_extract`、Rust 侧 `__xas_nomem` 重试与节点分配、xas_sibling/extract 逻辑）及新增 KUnit 用例 | R1-17：XArray 阶段 2 迁移 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 增加 lock_type/unlock_type、node_alloc C helper 与阶段 2 导出符号 | R1-17：保持锁类型与节点缓存语义 |
| 2026-12-24 | `linux/lib/xarray.c` | 阶段 3/4 增加 `#ifndef CONFIG_FERRIX_RUST_XARRAY` 包住 `xas_load`、`xas_get_mark`、`xas_set_mark`、`xas_clear_mark`、`xas_init_marks`、`xas_pause`、`__xas_prev`、`__xas_next`、`xa_get_mark` 及导出 | R1-18：XArray 核心读取/标记/遍历辅助迁移到 Rust |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 增加阶段 3 Rust 实现（xas_start/descend/reload、node marks 操作、xas_load/marks/init/pause/prev/next、xa_get_mark）与新增 KUnit 用例 | R1-18：XArray 核心只读与标记路径 Rust 化 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 导出阶段 3 的 9 个符号 | R1-18：保持导出 ABI |
| 2026-12-24 | `linux/lib/xarray.c` | 阶段 3B 增加 `#ifndef CONFIG_FERRIX_RUST_XARRAY` 包住 `xas_find`、`xas_find_marked`、`xas_find_conflict` 及已无 C 调用者的 `xas_move_index`、`xas_next_offset`、`set_bounds`、`xas_start` 静态 helper | R1-19：XArray find 家族迁移到 Rust |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 增加阶段 3B Rust 实现（`xas_find`/`xas_find_marked`/`xas_find_conflict`、xas_find_chunk、xas_move_index/xas_next_offset/max_index/xas_top、node marks 遍历） | R1-19：XArray 查找核心 Rust 化 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 增加 `xas_find`/`xas_find_marked`/`xas_find_conflict` 导出 | R1-19：保持原导出 ABI |
| 2026-12-24 | `linux/lib/xarray.c` | 阶段 4A 增加 `#ifndef CONFIG_FERRIX_RUST_XARRAY` 包住 `xas_destroy`、`xas_nomem`、`xas_create_range`、`xas_store` 及已无 C 调用者的 `xas_squash_marks`、`xas_set_offset`、`xas_shrink`、`xas_delete_node`、`update_node` 静态 helper | R1-20：XArray 写入/创建/释放主路径迁移到 Rust |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 增加阶段 4A Rust 实现（`xas_store`/`xas_create_range`/`xas_destroy`/`xas_nomem`，以及节点 alloc/update/expand/shrink/delete/free、marks squash 与 range 创建逻辑）及新增 KUnit 用例 | R1-20：XArray store/create/range/nomem Rust 化 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 增加 `node_rcu_free`/`node_call_rcu` C helper（RCU 释放与 node->array 标记）及 `xas_destroy`/`xas_nomem`/`xas_create_range`/`xas_store` 导出 | R1-20：保持节点生命周期语义与原导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_XARRAY=y` 时不再把 `xarray.o` 加入 `lib-y`，完全由 Rust 目标提供 XArray 实现 | R1-21：XArray 全量 Rust 化后跳过原 C 对象 |
| 2026-12-24 | `linux/ferrix/ferrix_xarray.rs` | 增加最后 6 个导出符号 `xas_split_alloc`、`xas_split`、`xas_try_split_min_order`、`xas_try_split`、`xa_store_range`、`xa_destroy`，以及 split node/marks 初始化、range 状态设置与 irqsave 锁封装；新增 split/try_split KUnit 用例 | R1-21：XArray 41/41 导出符号全部 Rust 化 |
| 2026-12-24 | `linux/ferrix/xarray_exports.c` | 增加最后 6 个符号导出，以及 `xa_lock_irqsave`/`xa_unlock_irqrestore` 和 `WARN_ON*` C helper | R1-21：保持完整导出 ABI 与锁/诊断语义 |
| 2026-12-24 | `linux/lib/Makefile` | 新增 `CONFIG_FERRIX_RUST_RADIX_TREE=y` 时不再把 `radix-tree.o` 加入 `lib-y`；原 C 实现在开关关闭时保持原样编译 | R1-22：radix-tree 全量 Rust 化并跳过原 C 对象 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_RADIX_TREE`（默认 N）并编译 `ferrix_radix_tree.o`、`radix_tree_exports.o` | R1-22：radix-tree Rust/C 二选一 |
| 2026-12-24 | `linux/ferrix/ferrix_radix_tree.rs` | 新增 `lib/radix-tree.c` 的完整 Rust 实现（节点 cache/RCU 释放/每 CPU 预加载、节点分配与 root 扩展、插入/查找/替换/删除、tags、迭代器/chunk 遍历/gang lookup、`radix_tree_init`、`idr_preload`/`idr_get_free`/`idr_destroy`）与 KUnit `ferrix_radix_tree` | R1-22：legacy radix-tree/IDR 依赖路径 Rust 化 |
| 2026-12-24 | `linux/ferrix/radix_tree_exports.c` | 定义并导出 per-CPU `radix_tree_preloads` 与 `radix_tree_node_cachep`，提供 slab/RCU/per-CPU/local_lock/GFP/WARN/cpuhp/init C helper，并导出 20 个原 radix-tree 符号 | R1-22：保持 radix-tree 导出 ABI、per-CPU 预加载与节点缓存语义 |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_MIN_HEAP=y` 时不再把 `min_heap.o` 加入 `lib-y` | R1-23：min-heap 全量 Rust 化并跳过原 C 对象 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_MIN_HEAP`（默认 N，select `MIN_HEAP`）并编译 `ferrix_min_heap.o`、`min_heap_exports.o` | R1-23：min-heap Rust/C 二选一 |
| 2026-12-24 | `linux/ferrix/ferrix_min_heap.rs` | 新增 `lib/min_heap.c` 的 Rust 实现（`__min_heap_init/peek/full/sift_down/sift_up/heapify_all/pop/pop_push/push/del`、元素交换与预分配存储布局）与 KUnit `ferrix_min_heap` | R1-23：min-heap 算法与 ABI Rust 化 |
| 2026-12-24 | `linux/ferrix/min_heap_exports.c` | 导出 10 个 `__min_heap_*` 符号 | R1-23：保持 min-heap 导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_MEMCAT_P=y` 时跳过 `memcat_p.o`；`CONFIG_FERRIX_RUST_CHECK_SIGNATURE=y` 时跳过 `check_signature.o` | R1-24：memcat_p 与 check_signature 的 Rust 替换对象切换 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_MEMCAT_P`、`FERRIX_RUST_CHECK_SIGNATURE`（默认 N，后者 select `CHECK_SIGNATURE`）及对应对象/导出 shim | R1-24：两项 leaf lib 的二选一配置 |
| 2026-12-24 | `linux/ferrix/ferrix_memcat_p.rs` | 新增 `__memcat_p` 的 Rust 实现与 KUnit `ferrix_memcat_p` | R1-24：NULL 终止指针数组合并 Rust 化 |
| 2026-12-24 | `linux/ferrix/ferrix_check_signature.rs` | 新增 `check_signature` 的 Rust 实现与 KUnit `ferrix_check_signature` | R1-24：MMIO 签名字节比较 Rust 化 |
| 2026-12-24 | `linux/ferrix/memcat_p_exports.c`、`check_signature_exports.c` | 导出 `__memcat_p`/`check_signature`，并提供 `readb` C helper | R1-24：保持导出 ABI 与 MMIO 访问语义 |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_UUID=y` 时不再把 `uuid.o` 加入 `lib-y` | R1-25：UUID/GUID 辅助 Rust 化并跳过原 C 对象 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_UUID`（默认 N）并编译 `ferrix_uuid.o`、`uuid_exports.o` | R1-25：UUID/GUID Rust/C 二选一 |
| 2026-12-24 | `linux/ferrix/ferrix_uuid.rs` | 新增 `lib/uuid.c` 的 Rust 实现（null/index 全局符号、随机 UUID/GUID 生成、格式校验与解析）与 KUnit `ferrix_uuid` | R1-25：UUID/GUID 辅助全量 Rust 化 |
| 2026-12-24 | `linux/ferrix/uuid_exports.c` | 导出原 9 个 UUID/GUID 符号与对应 GPL 属性 | R1-25：保持 UUID/GUID 导出 ABI |
| 2026-12-24 | `linux/lib/Makefile` | `CONFIG_FERRIX_RUST_WIN_MINMAX=y` 时不再把 `win_minmax.o` 加入 `lib-y` | R1-26：窗口 min/max 追踪器 Rust 化并跳过原 C 对象 |
| 2026-12-24 | `linux/ferrix/Kconfig`、`ferrix/Makefile` | 新增 `FERRIX_RUST_WIN_MINMAX`（默认 N）并编译 `ferrix_win_minmax.o`、`win_minmax_exports.o` | R1-26：win_minmax Rust/C 二选一 |
| 2026-12-24 | `linux/ferrix/ferrix_win_minmax.rs` | 新增 `lib/win_minmax.c` 的 Rust 实现（minmax 状态布局、running max/min 与 subwindow 更新）与 KUnit `ferrix_win_minmax` | R1-26：Nichols 窗口 min/max 算法 Rust 化 |
| 2026-12-24 | `linux/ferrix/win_minmax_exports.c` | 导出 `minmax_running_max`/`minmax_running_min` | R1-26：保持导出 ABI |

其余上游文件当前保持不变。
