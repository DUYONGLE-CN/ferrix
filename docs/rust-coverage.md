# FERRIX Rust 替换覆盖地图

本表跟踪“用 Rust 替换 Linux 7.4.0 内核实现”的主线进度。所有可切换组件
保留 Kconfig C 回退；发布/测试镜像只是验证工具。

状态说明：

- **已替换**：Rust 实现通过 KUnit/压力测试，可直接替换 C 对象。
- **驱动/实验**：FERRIX 驱动或抽象，非 C 文件逐项替换。
- **下一步**：R1/R2 候选。

| Kconfig / 模块 | 原 C 对象 | 状态 | 验证 |
| --- | --- | --- | --- |
| `FERRIX_RUST_BCD` | `lib/bcd.c` | 已替换（默认 C） | KUnit `ferrix_bcd` 2/2，双架构 |
| `FERRIX_RUST_MEMWEIGHT` | `lib/memweight.c` | 已替换（默认 C） | KUnit `ferrix_memweight` 2/2，双架构 |
| `FERRIX_RUST_CTYPE` | `lib/ctype.c` | 已替换（默认 C） | KUnit `ferrix_ctype` 2/2（ASCII/高位字节全部 256 项分类校验），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_RBTREE` | `lib/rbtree.c` | 已替换（默认 C） | KUnit `ferrix_rbtree` 3/3（随机 512 节点插入/删除不变量、遍历、`rb_replace_node*`、`rb_erase_linked`），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_SORT` | `lib/sort.c` | 已替换（默认 C） | KUnit `ferrix_sort` 3/3（1/2/4 字节元素、默认与自定义 swap、`sort_r` priv、`sort*_nonatomic`），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_LIST_SORT` | `lib/list_sort.c` | 已替换（默认 C） | KUnit `ferrix_list_sort` 3/3（稳定排序/重复键保序、空/单节点、512 节点随机压力、环状/prev 链完整性），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_STRING_HELPERS` | `lib/string_helpers.c` | 已替换（默认 C，依赖 `!FORTIFY_SOURCE`） | KUnit `ferrix_string_helpers` 5/5（`string_get_size` 10/2 进制与截断长度、转义/反转义及字典、`parse_int_array`、空白/比较/匹配/替换/补齐、分配与字符串数组辅助），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_BITMAP` | `lib/bitmap.c` | 已替换（默认 C） | KUnit `ferrix_bitmap` 4/4（比较/组合/尾部掩码、左右移位与 `bitmap_cut`、零区搜索/remap/onto/fold、分配与 arr32 往返），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_IDR` | `lib/idr.c` | 已替换（默认 C） | KUnit `ferrix_idr` 4/4（IDR 分配/查找/替换/删除、迭代与循环分配、IDA 范围分配/查找/释放、跨 1024 位 chunk 的 1100 项分配与销毁），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_FIND_BIT` | `lib/find_bit.c` | 已替换（默认 C） | KUnit `ferrix_find_bit` 4/4（first/next/last/nth、AND/ANDNOT/OR/三路组合、尾部越界忽略、clump8、随机置位），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_BITMAP_STR` | `lib/bitmap-str.c` | 已替换（默认 C） | KUnit `ferrix_bitmap_str` 3/3（`bitmap_parselist` 区间/分组/all/N 与错误码、`bitmap_parse` 十六进制分块与溢出、bitmask/list 输出及偏移读取），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_HEXDUMP` | `lib/hexdump.c` | 已替换（默认 C） | KUnit `ferrix_hexdump` 3/3（`hex_to_bin` 全字节表校验、`hex2bin`/`bin2hex`、`hex_dump_to_buffer` 分组/ASCII/截断向量、`print_hex_dump` 冒烟），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_DEC_AND_LOCK` | `lib/dec_and_lock.c` | 已替换（默认 C） | KUnit `ferrix_dec_and_lock` 2/2（spinlock/raw_spinlock 引用计数递减、锁状态与 irqsave 变体），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_BITREV` | `lib/bitrev.c` | 已替换（默认 C，依赖 `GENERIC_BITREVERSE`） | KUnit `ferrix_bitrev` 2/2（已知值/全字节双射校验），x86_64 通过；aarch64 配置未启用 `GENERIC_BITREVERSE`，原 C 文件本就不构建 |
| `FERRIX_RUST_ARGV_SPLIT` | `lib/argv_split.c` | 已替换（默认 C） | KUnit `ferrix_argv_split` 2/2（空白/制表符/换行拆分、空输入、NULL 终止、`argv_free`），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_BSEARCH` | `lib/bsearch.c` | 已替换（默认 C） | KUnit `ferrix_bsearch` 2/2（i32 查找命中/未命中、i64 边界与空数组），双架构；全量 QEMU 回归通过 |
| `FERRIX_RUST_HWEIGHT` | `lib/hweight.c` | 已替换（默认 C，依赖 `GENERIC_HWEIGHT`） | KUnit `ferrix_hweight` 2/2（8/16 位掩码高位忽略、32/64 位典型值），aarch64 通过；x86_64 使用架构 `hweight.S`，原 C 文件不构建 |
| `FERRIX_RUST_XARRAY` | `lib/xarray.c` | 已替换（默认 C） | 全部 41/41 个导出符号 Rust 化（load/find/erase/marks/order/delete-node、store/cmpxchg/insert/alloc/extract、xas_load/marks/pause/prev/next/find*、xas_store/create_range/destroy/nomem、xas_split*/try_split*、xa_store_range/xa_destroy）；启用时跳过 `lib/xarray.o`；KUnit `ferrix_xarray` 7/7（含跨 chunk create_range、nomem/destroy 与 split/try_split）双架构通过；全量 QEMU 回归通过 |
| `FERRIX_RUST_RADIX_TREE` | `lib/radix-tree.c` | 已替换（默认 C） | 完整 legacy radix-tree API Rust 化：节点缓存/RCU 释放/每 CPU 预加载、插入/查找/槽查找/替换/删除、三个 tag 操作、迭代器与 chunk/gang lookup、`idr_preload`/`idr_get_free`/`idr_destroy`/`idr_*` 依赖 helper、`radix_tree_init`；启用时跳过 `lib/radix-tree.o`；KUnit `ferrix_radix_tree` 3/3（插入/查找/删除、tags 与 gang lookup、preload 往返）双架构通过，且 Rust IDR 的 `ferrix_idr` 4/4 经由 `idr_get_free`/`radix_tree_*` 路径通过 |
| `FERRIX_RUST_MIN_HEAP` | `lib/min_heap.c` | 已替换（默认 C，select `MIN_HEAP`） | 10 个 `__min_heap_*` 导出全部 Rust 化（初始化、peek/full、sift down/up、heapify_all、push/pop/pop_push/del 及自定义 less/swp 回调）；启用时跳过 `lib/min_heap.o`；KUnit `ferrix_min_heap` 3/3（push/pop 顺序、删除/替换与自定义 swap、预分配存储与 heapify）双架构通过 |
| `FERRIX_RUST_MEMCAT_P` | `lib/memcat_p.c` | 已替换（默认 C） | `__memcat_p` Rust 实现（NULL 终止指针数组合并、溢出检查/`__kmalloc_noprof` 分配与终止符）；启用时跳过 `lib/memcat_p.o`；KUnit `ferrix_memcat_p` 2/2（合并顺序、空数组组合）双架构通过 |
| `FERRIX_RUST_CHECK_SIGNATURE` | `lib/check_signature.c` | 已替换（默认 C，select `CHECK_SIGNATURE`） | `check_signature` Rust 实现（`readb` 比较、长度 0/前缀/不匹配语义），C shim仅提供 readb helper；启用时跳过 `lib/check_signature.o`；KUnit `ferrix_check_signature` 2/2（匹配/不匹配/前缀、零长度/NUL 字节）双架构通过 |
| `FERRIX_RUST_UUID` | `lib/uuid.c` | 已替换（默认 C） | `guid_null`/`uuid_null`/`guid_index`/`uuid_index` 全局符号与 `generate_random_uuid`/`generate_random_guid`/`guid_gen`/`uuid_gen`/`uuid_is_valid`/`guid_parse`/`uuid_parse` 全部 Rust 化；启用时跳过 `lib/uuid.o`；KUnit `ferrix_uuid` 2/2（格式校验/UUID/GUID 解析字节序、随机生成 version-4/variant 与 null 值）双架构通过；`lib/vsprintf` 的 UUID/GUID 格式化继续通过 `uuid_index`/`guid_index` 使用 |
| `FERRIX_RUST_WIN_MINMAX` | `lib/win_minmax.c` | 已替换（默认 C） | `minmax_running_max`/`minmax_running_min` 及内部 min/max subwindow 状态更新 Rust 化；启用时跳过 `lib/win_minmax.o`；KUnit `ferrix_win_minmax` 2/2（max/min 多段窗口序列、1/4 与 1/2 窗口替换、重置与窗口过期）双架构通过 |
| `FERRIX_RUST_VIRTIO_*` | 对应 virtio C 驱动 | 驱动/实验（可选替换） | virtio-rng/console/blk/net；blk/boot/ext4、net/DHCP/ping/SSH 双架构 |
| `FERRIX_DEV` / `FERRIX_HELLO` | 无（新增） | 驱动/实验 | `/dev/ferrix`、模块加载日志 |

## R1 后续候选（按此顺序）

1. `lib/maple_tree.c` 等容器
2. 继续挑选小体量叶子库（`lib/min_heap.c` 已于 R1-23 完成）

## R2 及以后候选

- `kernel/locking/`：mutex/spinlock 等（保留 lockdep）
- 引用计数 / 原子 / 位图辅助
- `kernel/time/`：timer wheel / 时钟基础设施
- `mm/`：页分配、slab、VMA
- `fs/`：VFS 核心
- `net/`：net core 与协议栈
- `kernel/sched/`、进程/IPC、架构启动路径

本文件随主线任务持续更新；修改记录同步写入 `docs/modifications.md`。
