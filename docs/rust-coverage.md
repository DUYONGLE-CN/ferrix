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
| `FERRIX_RUST_XARRAY`（阶段 4A/4） | `lib/xarray.c` | **部分替换进行中**（默认 C；split/range/destroy 仍 C） | 已迁移 35/41 导出符号：阶段 1+2 的 19 个 + 阶段 3 的 9 个（xas_load/marks/pause/prev/next/xa_get_mark）+ `xas_find`、`xas_find_marked`、`xas_find_conflict` + 阶段 4A 的 `xas_store`、`xas_create_range`、`xas_destroy`、`xas_nomem`（含节点创建/扩容/收缩/释放与 marks squash 私有逻辑）；KUnit `ferrix_xarray` 6/6（含跨 chunk 的 create_range、nomem/destroy 及错误恢复）双架构通过；剩余 6 个导出符号（`xas_split_alloc`、`xas_split`、`xas_try_split_min_order`、`xas_try_split`、`xa_store_range`、`xa_destroy`）待最后阶段 |
| `FERRIX_RUST_VIRTIO_*` | 对应 virtio C 驱动 | 驱动/实验（可选替换） | virtio-rng/console/blk/net；blk/boot/ext4、net/DHCP/ping/SSH 双架构 |
| `FERRIX_DEV` / `FERRIX_HELLO` | 无（新增） | 驱动/实验 | `/dev/ferrix`、模块加载日志 |

## R1 后续候选（按此顺序）

1. `lib/xarray.c`（XArray 核心容器）
2. `lib/maple_tree.c` 等容器

## R2 及以后候选

- `kernel/locking/`：mutex/spinlock 等（保留 lockdep）
- 引用计数 / 原子 / 位图辅助
- `kernel/time/`：timer wheel / 时钟基础设施
- `mm/`：页分配、slab、VMA
- `fs/`：VFS 核心
- `net/`：net core 与协议栈
- `kernel/sched/`、进程/IPC、架构启动路径

本文件随主线任务持续更新；修改记录同步写入 `docs/modifications.md`。
