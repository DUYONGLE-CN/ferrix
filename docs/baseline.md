# Linux 7.4 基线构建与启动记录

环境：WSL2 Ubuntu 24.04，20 核 / 14 GiB，GCC 13.3.0，GNU ld 2.42，
GNU make 4.3，rustc 1.100.1，bindgen 0.73.2，libclang 18，QEMU 8.2.2。

## 1. 源码与构建目录

为保持仓库内 `linux/` 完全未被构建产物污染，基线构建在 WSL 原生文件系统进行：

```sh
export BUILD=$HOME/ferrix-build
mkdir -p "$BUILD"
tar -xJf /mnt/d/agent_workspace/Ferrix/linux-7.4.tar.xz -C "$BUILD"
mv "$BUILD/linux-7.4" "$BUILD/src"
```

采用 out-of-tree 构建：

```sh
cd "$BUILD/src"
make O="$BUILD/out-x86_64" x86_64_defconfig
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- defconfig
```

## 2. 未修改 Linux 7.4 基线构建

```sh
make O="$BUILD/out-x86_64" -j10 bzImage
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -j10 Image
```

结果（均已验证 exit status 0）：

- `out-x86_64/arch/x86/boot/bzImage`：约 15 MiB
- `out-arm64/arch/arm64/boot/Image`：约 51 MiB
- 版本字符串：`Linux version 7.4.0 ...`，编译器分别为 GCC 13.3.0 与
  aarch64-linux-gnu-gcc 13.3.0
- 构建产物复制到：`build/baseline/x86_64/`、`build/baseline/aarch64/`

## 3. 最小 initramfs

`scripts/baseline-init.c` 是静态链接的 PID 1：

- 打印 `uname` 结果（`Linux 7.4.0 x86_64` / `Linux 7.4.0 aarch64`）；
- 打印 `FERRIX-BASELINE: userspace init reached (pid=1)`；
- 等待 1 秒让串口输出排空，然后 `reboot(RB_POWER_OFF)`。

编译与打包：

```sh
gcc -static -O2 -o init-x86_64 scripts/baseline-init.c
aarch64-linux-gnu-gcc -static -O2 -o init-aarch64 scripts/baseline-init.c
# 以 root 创建 /dev/console (c 5 1)、/dev/null (c 1 3)，再：
find . -print0 | cpio --null -o --format=newc | gzip -9 > initramfs.cpio.gz
```

归档位于 `build/baseline/<arch>/initramfs.cpio.gz`。

## 4. QEMU 启动验证

x86_64：

```sh
qemu-system-x86_64 \
  -kernel build/baseline/x86_64/bzImage \
  -initrd build/baseline/x86_64/initramfs.cpio.gz \
  -append 'console=ttyS0 rdinit=/init' \
  -m 1024 -display none -serial stdio -monitor none -no-reboot
```

aarch64：

```sh
qemu-system-aarch64 -machine virt -cpu cortex-a72 \
  -kernel build/baseline/aarch64/Image \
  -initrd build/baseline/aarch64/initramfs.cpio.gz \
  -append 'console=ttyAMA0 rdinit=/init' \
  -m 1024 -display none -serial stdio -monitor none -no-reboot
```

关键输出（完整日志在 `build/logs/{x86_64,aarch64}-boot.log`）：

```text
Linux version 7.4.0 ...
Run /init as init process
FERRIX-BASELINE: uname: Linux 7.4.0 x86_64
FERRIX-BASELINE: userspace init reached (pid=1)
reboot: Power down
```

```text
Linux version 7.4.0 ...
Run /init as init process
FERRIX-BASELINE: uname: Linux 7.4.0 aarch64
FERRIX-BASELINE: userspace init reached (pid=1)
reboot: Power down
```

两次 QEMU 均以退出码 0 正常关机。

## 5. CONFIG_RUST 接入

环境准备：

```sh
rustup component add rust-src rustfmt clippy
cargo install --locked bindgen-cli      # 0.73.2，>= 0.71.1
apt-get install libclang-dev            # libclang 18
```

可用性检查（两架构均打印 `Rust is available!`）：

```sh
make O="$BUILD/out-x86_64" rustavailable
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- rustavailable
```

开启配置与模块：

```sh
cd "$BUILD/src"
./scripts/config --file "$BUILD/out-x86_64/.config" \
  -e RUST -e SAMPLES -e SAMPLES_RUST \
  -e SAMPLE_RUST_MINIMAL -e SAMPLE_RUST_PRINT
make O="$BUILD/out-x86_64" olddefconfig

./scripts/config --file "$BUILD/out-arm64/.config" \
  -e RUST -e SAMPLES -e SAMPLES_RUST \
  -e SAMPLE_RUST_MINIMAL -e SAMPLE_RUST_PRINT
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- olddefconfig
```

重新构建：

```sh
make O="$BUILD/out-x86_64" -j10 bzImage
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -j10 Image
```

两套构建 exit status 0。产物复制到 `build/rust/<arch>/`。

QEMU 启动后，日志中出现两个上游 Rust 示例的 initcall：

```text
[    6.416747] rust_minimal: Rust minimal sample (init)
[    6.417162] rust_print: Rust printing macros sample (init)
...
FERRIX-BASELINE: uname: Linux 7.4.0 x86_64
FERRIX-BASELINE: userspace init reached (pid=1)
[    9.109480] reboot: Power down
```

```text
[    4.954835] rust_minimal: Rust minimal sample (init)
[    4.955416] rust_print: Rust printing macros sample (init)
...
FERRIX-BASELINE: uname: Linux 7.4.0 aarch64
FERRIX-BASELINE: userspace init reached (pid=1)
[    6.788205] reboot: Power down
```

这表明 CONFIG_RUST 已编译进内核并在两个架构上执行。

## 6. FERRIX Rust 骨架模块

在 `linux/ferrix/` 新增 FERRIX 自有目录，并接入顶层 `Kconfig`/`Kbuild`：

- `linux/ferrix/Kconfig`：`CONFIG_FERRIX`、`CONFIG_FERRIX_HELLO`
- `linux/ferrix/Makefile`：`obj-$(CONFIG_FERRIX_HELLO) += ferrix_hello.o`
- `linux/ferrix/ferrix_hello.rs`：最小 `kernel::Module`，初始化时打印
  `FERRIX Rust module loaded`
- 顶层修改：`source "ferrix/Kconfig"`、`obj-$(CONFIG_FERRIX) += ferrix/`

配置：

```sh
./scripts/config --file "$BUILD/out-x86_64/.config" -e FERRIX -e FERRIX_HELLO
make O="$BUILD/out-x86_64" olddefconfig
./scripts/config --file "$BUILD/out-arm64/.config" -e FERRIX -e FERRIX_HELLO
make O="$BUILD/out-arm64" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- olddefconfig
```

重新构建 `bzImage` / `Image`（exit status 0），启动日志（完整日志在
`build/logs/{x86_64,aarch64}-ferrix-boot.log`）：

```text
[    4.700577] ferrix_hello: FERRIX Rust module loaded
[    6.645546] rust_minimal: Rust minimal sample (init)
...
FERRIX-BASELINE: uname: Linux 7.4.0 x86_64
FERRIX-BASELINE: userspace init reached (pid=1)
```

```text
[    3.856154] ferrix_hello: FERRIX Rust module loaded
[    5.625982] rust_minimal: Rust minimal sample (init)
...
FERRIX-BASELINE: uname: Linux 7.4.0 aarch64
FERRIX-BASELINE: userspace init reached (pid=1)
```

代码约定见 `docs/rust-conventions.md`，上游修改记录见 `docs/modifications.md`。

## 7. FERRIX 字符设备 `/dev/ferrix`

阶段 3 的第一块叶子驱动：`linux/ferrix/ferrix_dev.rs`

- misc 设备名 `ferrix`，生成 `/dev/ferrix`；
- 每个打开文件持有 `Mutex<Inner>`，含一个 `i32` 值和一个 `KVVec<u8>` 缓冲区；
- 支持 `read`/`write` 与三个 ioctl：
  - `_IO('F', 0x80)`：hello；
  - `_IOR('F', 0x81, int)`：读取值；
  - `_IOW('F', 0x82, int)`：设置值。
- 配置：`CONFIG_FERRIX_DEV=y`（tristate 开关）。

`scripts/baseline-init.c` 挂载 devtmpfs 后打开 `/dev/ferrix`，执行 ioctl 与
`write`/`read` 验证，并输出：

```text
FERRIX-DEV: initial=0 set=305419896 got=305419896
FERRIX-DEV: write=12 read=12 data="hello ferrix"
FERRIX-DEV: test passed
```

两架构构建 exit status 0，QEMU 启动日志（完整日志在
`build/logs/{x86_64,aarch64}-ferrix-dev-boot.log`）：

```text
[    4.541228] ferrix_hello: FERRIX Rust module loaded
[    4.541278] ferrix_dev: FERRIX char device initialising
FERRIX-BASELINE: uname: Linux 7.4.0 x86_64
FERRIX-BASELINE: userspace init reached (pid=1)
FERRIX-DEV: initial=0 set=305419896 got=305419896
FERRIX-DEV: write=12 read=12 data="hello ferrix"
FERRIX-DEV: test passed
[    9.445988] reboot: Power down
```

aarch64 同样通过（`FERRIX-DEV: test passed`，QEMU 退出码 0）。

## 8. 首个 C/Rust 二选一叶子库：`lib/bcd.c` → Rust

选择 `lib/bcd.c`（只导出 `_bcd2bin`/`_bin2bcd` 两个无副作用的纯函数）作为
第一个可切换的 C/Rust 叶子子系统；`virtio-console` 暂缺 Rust 侧 virtio 抽象，
留到后续。

- 新增 `linux/ferrix/ferrix_bcd.rs`：GPL-2.0-only，Rust 实现 `_bcd2bin`、
  `_bin2bcd`，与 C 版本语义一致（含 `wrapping_*` 运算），并包含 Rust KUnit
  测试 `#[kunit_tests(ferrix_bcd)]`。
- 新增 `linux/ferrix/bcd_exports.c`：为 Rust 符号生成 `EXPORT_SYMBOL`，保持模块
  可见性。
- `linux/ferrix/Kconfig` 新增 `CONFIG_FERRIX_RUST_BCD`（bool，默认 N）。
  为 N 时使用原始 `lib/bcd.c`；为 Y 时 `linux/lib/Makefile` 不编译 `bcd.o`，
  改编译 `ferrix_bcd.o`。
- `linux/lib/Makefile` 增加条件编译（带 `FERRIX` 修改日期标注）。

验证命令：

```sh
# 显式开启 Rust 版 BCD，并启用 KUnit
./scripts/config --file "$BUILD/out-x86_64/.config" -e KUNIT -e FERRIX_RUST_BCD
make O="$BUILD/out-x86_64" olddefconfig
make O="$BUILD/out-x86_64" -j10 bzImage
```

QEMU 启动参数追加：

```text
kunit.enable=1 kunit.filter_glob=ferrix_bcd
```

两架构（`#5` 内核，构建 exit status 0）的 KUnit 输出：

```text
[    9.164794] KTAP version 1
[    9.205842]     # Subtest: ferrix_bcd
[    9.265742]     ok 1 bcd_known_values
[    9.290144]     ok 2 bcd_roundtrip_0_to_99
[    9.290180] # ferrix_bcd: pass:2 fail:0 skip:0 total:2
[    9.290263] ok 1 ferrix_bcd
```

```text
[    7.390881] KTAP version 1
[    7.391581]     # Subtest: ferrix_bcd
[    7.474105]     ok 1 bcd_known_values
[    7.475464]     ok 2 bcd_roundtrip_0_to_99
[    7.475514] # ferrix_bcd: pass:2 fail:0 skip:0 total:2
[    7.475598] ok 1 ferrix_bcd
```

补充核验：

- `nm vmlinux | grep ' _bcd2bin$'` 能解析到 Rust 编译出的符号；
- 当前构建里 `lib/built-in.a` 不含 `bcd.o`，`ferrix/built-in.a` 含
  `ferrix_bcd.o` 与 `bcd_exports.o`；
- 未开启 `CONFIG_FERRIX_RUST_BCD` 的基线构建日志中仍有 `CC lib/bcd.o`，
  默认 C 路径保持不变。

## 9. 第二个 C/Rust 二选一叶子库：`lib/memweight.c` → Rust

- 新增 `linux/ferrix/ferrix_memweight.rs`：GPL-2.0-only，Rust 实现
  `memweight(const void *ptr, size_t bytes)`，按字节统计置位数（与端序/对齐无关），
  含 KUnit 测试 `#[kunit_tests(ferrix_memweight)]`（`memweight_empty`、
  `memweight_known_bytes`）。
- 新增 `linux/ferrix/memweight_exports.c`：`EXPORT_SYMBOL(memweight)`。
- `CONFIG_FERRIX_RUST_MEMWEIGHT`（bool，默认 N 保留 C）；Y 时 `lib/Makefile`
  跳过 `memweight.o`，改编译 `ferrix_memweight.o`。

两架构（`#6` 内核，构建 exit status 0）KUnit 结果：

```text
[    7.685113] # ferrix_bcd: pass:2 fail:0 skip:0 total:2
[    7.828967] # ferrix_memweight: pass:2 fail:0 skip:0 total:2
```

aarch64 同样通过：

```text
[    5.511624] # ferrix_bcd: pass:2 fail:0 skip:0 total:2
[    5.512305] # ferrix_memweight: pass:2 fail:0 skip:0 total:2
```

对象核验：`lib/built-in.a` 不含 `bcd.o`/`memweight.o`，`ferrix/built-in.a` 含
`ferrix_bcd.o`、`ferrix_memweight.o` 及对应导出 shim；`nm vmlinux` 可见
`_bcd2bin`、`_bin2bcd`、`memweight` 三个 Rust 符号。

## 10. 产物索引

| 路径 | 内容 |
| --- | --- |
| `build/baseline/<arch>/` | 未修改基线内核镜像、config、initramfs、build.log |
| `build/rust/<arch>/` | CONFIG_RUST + 示例模块内核镜像、config、initramfs、build.log |
| `build/ferrix/<arch>/` | 加入 `ferrix_hello` 骨架模块的内核镜像、config、initramfs、build.log |
| `build/ferrix-dev/<arch>/` | 加入 `ferrix_dev` 字符设备的内核镜像、config、initramfs、build.log |
| `build/ferrix-bcd/<arch>/` | Rust BCD 替换 + KUnit 测试内核镜像、config、initramfs、build.log |
| `build/ferrix-memweight/<arch>/` | Rust BCD + memweight 替换 + KUnit 内核镜像、config、initramfs、build.log |
| `build/logs/*-boot.log` | 各阶段启动串口日志（含 KUnit TAP 输出） |
| `build/logs/*-build.log` | 完整构建日志 |
| `scripts/run-linux-qemu.sh` | 快速启动脚本（`baseline`、`rust`、`ferrix`、`ferrix-dev`） |
