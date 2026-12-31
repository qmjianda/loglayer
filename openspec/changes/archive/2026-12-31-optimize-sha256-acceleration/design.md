## Context

`crates/loglayer-core/src/sha256.rs` 当前为自研纯标量 SHA-256（`compress` 逐块 64 轮、`update` 64 字节块循环、`finalize` 手写 padding、`finalize_hex` 逐字节 `write!("{byte:02x}")`），公开接口：

```rust
#[derive(Clone)]
pub struct Sha256 { /* state, buffer, buffer_len, total_len */ }
impl Default for Sha256
impl Sha256 {
    pub fn new() -> Self;
    pub fn update(&mut self, data: &[u8]);
    pub fn finalize(self) -> [u8; 32];
    pub fn finalize_hex(self) -> String;
}
pub fn sha256_hex(data: &[u8]) -> String;
```

全部调用点（以现有代码为准）：

- `text_validation.rs`：
  - `inspect_internal` / `inspect_log_file`（`compute_hash=true`）：对整文件 mmap 数据做一次 `Sha256::update(data) → finalize_hex` 生成 `TextFileSnapshot.sha256`（1.3GB 约 3.77s，占 `inspect_log_file` 4.05s 中约 93%）。`inspect_text_file`/`validate_log_file`（快速路径 `compute_hash=false`）不哈希。
  - `StreamScanner`/`StringsExtractor`（`output_hasher: Option<Sha256>`）：转换时对写出的输出字节流式哈希生成 `output_sha256`。
  - `convert_log_file_snapshot`：预检阶段 `input_hash`（读取截止前缀 `snapshot.cutoff_byte` 全量哈希并与 `snapshot.sha256` 比对）；转换阶段 `input_hasher`（读取输入前缀同时哈希，结束后再次校验）；`StreamScanner` 输出哈希；`verify_derived_output` 读取并严格校验输出文件同时做一次全量 SHA 并比对 `outcome.output_sha256`。因此 1.3GB 合法输入转换路径共做 4 次全文件 SHA（2 次输入 + 2 次输出），审计按约 3 次估算约 11.5s。
- `source.rs`：
  - `content_fingerprint(data)`：≤512KiB 全量哈希；大文件取首尾 16KiB + 其余 31 个 16KiB 窗口（共 544KiB）流式 `update` 后 `finalize_hex`；`content_prefix_matches` 与 `SourceFile::open`/`open_incremental` 重开共享该指纹。
  - `file_content_fingerprint(path)`：与 `content_fingerprint` 相同采样策略但不 mmap 整文件，按窗口 `seek/read_exact` 后 `update`。被 `compressed.rs::source_ids_with_key`（gzip 解压缓存 key 与文件名）、`export_view.rs` 导出一致性基线、`host.rs` 状态校验、`open_validated`/watch 等调用。
- 宿主/导入：`crates/loglayer-local/src/export_view.rs`、`host.rs` 复用 `file_content_fingerprint`；协议字段 `TextFileSnapshot.sha256`、`ConversionRecord.sourceSha256/outputSha256` 与 gzip 缓存快照文件名都依赖该 64 位小写 hex 输出。

约束：只做性能优化、不新增功能；输出必须与旧实现逐字节相同（快照/转换记录/内容指纹/gzip 缓存键不迁移）；公开 API 签名与消费式 `finalize`、`Clone`/`Default` 语义保持；不修改协议/前端/持久化格式/版本号；不触碰既有第 1–8 轮未提交改动、`access.rs`、`rpc.rs`、既有其它 OpenSpec；Phase 1 不改生产/测试代码。

## Goals / Non-Goals

**Goals:**

- 用成熟开源实现替换自研标量 SHA-256，在支持 SHA-NI 的 x86/x86_64 上取得 ≥5× 的大文件哈希加速，并显著降低 `inspect_log_file`、`convert_log_file_snapshot`、`file_content_fingerprint`/gzip 热缓存路径耗时。
- 保持 `Sha256`/`sha256_hex` 公开 API、64 位小写 hex、任意分片流式、空输入/边界长度、`Clone`/`Default`/消费式 `finalize` 语义与全部调用点结果完全一致；不引入 C/汇编工具链或跨平台构建风险。
- 用旧标量参考实现的差分测试 + 集成回归测试锁定等价性，不写脆弱绝对耗时单测；记录可复现基线与同轮复测数字。

**Non-Goals:**

- 不改变 SHA-256 算法/摘要格式、快照/缓存/记录 schema、协议字段与前端行为。
- 不新增并行分片哈希/GPU/外部命令等改变语义或平台假设的方案；不优化 SHA-256 之外的校验/编码/解压扫描逻辑；不修改 `text_validation.rs`/`source.rs`/`compressed.rs` 逻辑（仅 `sha256.rs` 封装与依赖）。
- 不升版本、不发布、不归档、不 commit、不格式化既有未提交改动。

## 实测环境与基线（Phase 1）

- 环境：WSL2 Linux `6.6.87.2-microsoft-standard-WSL2` x86_64，16 逻辑 CPU，11GiB RAM；`rustc 1.101.0 (4fe83d837 2026-12-22)`，`cargo 1.101.0`；`/proc/cpuinfo` flags 含 `sha_ni`、`avx2`。
- 大文件 fixture：`/tmp/opencode/large_test.log`，1,311,409,579 字节 / 22,919,353 行（ASCII CRLF），SHA-256 期望 `f893cda0205160ec510cef0494d4c47198a75e8a0e4ea3f66e3a837f531126c0`。
- gz fixture：`/tmp/opencode/sha256_eval/fixtures/g0..g29.gz`（30 个，每个 117,821–117,822 字节随机 gzip），热缓存工作区 `/tmp/opencode/sha256_eval/workspace`。
- 临时项目（仓库外，路径依赖 `crates/loglayer-core`，未改仓库代码，Phase 1 结束清理）：`/tmp/opencode/sha256_eval`、`/tmp/opencode/sha2_api_check`。
- 命令：`cargo build --release`；`./target/release/sha256_eval correctness|small|big|chunks|inspect|fingerprint|convert`；强制软件路径：`RUSTFLAGS='--cfg sha2_256_backend="soft"' cargo build --release --target-dir target-soft`（sha2 0.11.3 对照）与 `cargo build --release --features soft10 --target-dir target-soft10`（sha2 0.10.9 `force-soft`）；跨平台：`cargo check --release --target x86_64-unknown-linux-musl`、`cargo check --release --target x86_64-pc-windows-gnu`（在 `sha2_api_check` 中）。
- 计时口径：每项预热 1 次后 3 轮（小数据/指纹为 5 轮，指纹 1.3GB 为 10 轮）取中位数并记录原始值；`large_test.log` 在预热后被页缓存热读（11GiB 内存可容纳 1.3GB），mmap 只读；`convert` 每轮删除输出目录后重新转换（含写盘/fsync，非纯 CPU）；所有数字为真实 stdout，未修改；`sha2` 候选数字除特别注明外均为 0.10.9 默认（SHA-NI）构建。

### 当前自研标量实现基线（真实原始值）

| 场景 | 中位 (ms) | 原始值 (ms) |
|:-----|-----:|:-----|
| 整块 1.3GB `update(data)`（第 1 轮） | 3773.6023 | [3768.831, 3773.602, 3788.482] |
| 整块 1.3GB（第 2 轮） | 3853.3360 | [3830.286, 3884.911, 3853.336] |
| 整块 1.3GB（软路径对照轮） | 3899.7342 | [3918.954, 3875.867, 3899.734] |
| 1MiB 分块 1.3GB（第 1 轮） | 3784.6514 | [3784.174, 3788.105, 3784.651] |
| 1MiB 分块 1.3GB（第 2 轮） | 3829.1714 | [3837.903, 3829.171, 3794.621] |
| 64KiB 分块 1.3GB | 3889.3540 | [3848.488, 3930.214, 3889.354] |
| 4KiB 分块 1.3GB | 3832.9990 | [3826.415, 3884.299, 3832.999] |
| `sha256_hex` x100k 空数据 | 50.3435 | [50.11, 50.344, 50.055, 50.943, 50.763] |
| `sha256_hex` x100k 3B | 53.4456 | [53.446, 56.457, 55.822, 52.666, 53.399] |
| `sha256_hex` x100k 63B | 71.9144 | [71.914, 72.623, 70.978, 71.71, 72.1] |
| `sha256_hex` x100k 64B | 76.2542 | [77.046, 74.564, 76.254, 73.815, 76.526] |
| `sha256_hex` x100k 65B | 73.7457 | [73.49, 75.315, 74.809, 71.017, 73.746] |
| `sha256_hex` x100k 1KiB | 354.8760 | [358.81, 354.876, 379.951, 352.898, 354.342] |
| 空/3B/63B/64B/65B/1KiB `update+finalize` x100k（仅哈希，无 hex） | 21.0437 / 21.2341 / 38.9773 / 38.0698 / 38.5033 / 312.4032 | [20.445, 21.044, 21.166, 20.655, 21.187] / [22.069, 20.869, 21.238, 20.471, 21.234] / [38.624, 39.543, 38.977, 38.937, 39.275] / [41.786, 38.731, 37.821, 38.07, 37.808] / [38.715, 37.871, 38.503, 39.969, 38.326] / [310.481, 309.788, 316.392, 318.991, 312.403] |
| 流式 1MiB x20（1B 段） | 129.5381 | [129.538, 124.929, 125.971, 129.743, 136.336] |
| 流式 1MiB x20（63B 段） | 63.5538 | [63.179, 63.63, 64.161, 63.554, 63.142] |
| 流式 1MiB x20（64B 段） | 65.3430 | [62.619, 65.528, 65.343, 65.634, 61.813] |
| 流式 1MiB x20（65B 段） | 63.2782 | [68.431, 66.272, 62.584, 63.184, 63.278] |
| 流式 1MiB x20（1023B 段） | 60.8880 | [60.888, 60.747, 65.848, 62.022, 60.259] |
| `inspect_log_file` 1.3GB | 4048.3564 | [4047.320, 4054.757, 4048.356] |
| `convert_log_file_snapshot` 1.3GB（UTF-8 默认策略，含输出写盘/fsync） | 19093.7073 | [19142.871, 19093.707, 18942.909] |
| `file_content_fingerprint` 1.3GB（第 1 轮） | 1.5466 | [1.526, 1.602, 1.55, 1.506, 1.565, 1.504, 1.519, 1.555, 1.512, 1.547] |
| `file_content_fingerprint` 1.3GB（第 2 轮） | 1.7437 | [1.675, 1.766, 1.744, 1.737, 1.734, 1.726, 1.76, 1.735, 1.759, 1.797] |
| 544KiB 指纹采样字节 `sha256_hex`（第 1/2 轮） | 1.5052 / 1.7094 | [1.57, 1.514, 1.496, 1.505, 1.505] / [1.671, 1.768, 1.674, 1.709, 1.813] |
| 30 个 115KB gz 热缓存 `materialize_gzip`（第 1/2 轮） | 12.1495 / 13.2375 | [12.281, 11.974, 11.96, 12.149, 12.307] / [13.386, 13.367, 13.237, 13.047, 13.056] |
| 30 个 gz 各自 `file_content_fingerprint`（第 1/2 轮） | 10.2654 / 10.4573 | [10.618, 10.265, 10.227, 10.618, 10.14] / [11.301, 10.501, 10.421, 10.457, 10.318] |
| 30 个 gz 原始字节 `sha256_hex` | 10.3730 | [10.385, 10.403, 10.12, 10.373, 10.115] |

说明：小数据 `sha256_hex` 中约 29–32ms/100k（约 0.3µs/次）为现有 `finalize_hex` 的逐字节 `write!` 格式化开销，新旧实现共用同一格式化代码；哈希本体从 21.0ms/100k 降至约 4.5–4.9ms/100k（sha2 0.11.3 仅哈希测量；0.10.9 同 crate 族）。

### 候选实现实测（sha2 crate，真实原始值）

| 场景 | 中位 (ms) | 原始值 (ms) | 对比 |
|:-----|-----:|:-----|:-----|
| sha2 0.10.9 整块 1.3GB | 632.9860 | [641.326, 632.986, 632.767] | vs 同轮旧 3853.3360 = **6.09×** |
| sha2 0.10.9 1MiB 分块 1.3GB | 627.7218 | [626.235, 627.722, 630.132] | vs 同轮旧 3829.1714 = **6.10×** |
| sha2 0.10.9 64KiB 分块 1.3GB | 677.7269 | [682.737, 675.415, 677.727] | vs 同轮旧 3889.3540 = 5.74× |
| sha2 0.10.9 4KiB 分块 1.3GB | 626.5038 | [615.144, 640.541, 626.504] | vs 同轮旧 3832.9990 = 6.12× |
| sha2 0.11.3 整块/1MiB（对照） | 625.1414 / 626.7916 | [640.44, 622.634, 625.141] / [626.792, 624.783, 626.858] | 与 0.10.9 同轮差约 1.3%（625.1 vs 633.0） |
| sha2 0.10.9 `sha256_hex` x100k 空/3B/63B/64B/65B/1KiB | 33.8735 / 36.9637 / 40.4012 / 43.1292 / 40.9690 / 85.4330 | 各 5 轮原始值与旧同量级（例 3B [37.456, 36.436, 36.964, 39.235, 36.282]） | 较旧 1.49× / 1.45× / 1.78× / 1.77× / 1.80× / 4.15× |
| sha2 0.10.9 流式 1MiB x20（1/63/64/65/1023B 段） | 44.3924 / 12.5049 / 10.5013 / 12.4514 / 9.8609 | 例 64B [10.581, 10.409, 10.506, 10.489, 10.501] | 旧 129.5381 / 63.5538 / 65.3430 / 63.2782 / 60.8880，约 2.9–6.2× |
| sha2 0.10.9 544KiB 指纹采样 `sha256_hex` | 0.2713 | [0.272, 0.271, 0.279, 0.271, 0.271] | vs 同轮旧 1.7094 = **6.30×** |
| sha2 0.10.9 30 个 gz 原始字节 `sha256_hex` | 1.6559 | [1.635, 1.863, 1.656, 1.688, 1.642] | vs 同轮旧 10.3730 = **6.26×** |
| sha2 0.10.9 `force-soft` 整块 1.3GB（非 x86/SHA-NI fallback） | 3102.0059 | [3080.62, 3189.111, 3102.006] | vs 同构建旧 3899.7342 = **1.24× 更快，不回退** |
| sha2 0.11.3 强制 soft 整块 1.3GB（对照） | 3092.8978 | [3141.374, 3092.898, 3074.684] | 与 0.10.9 force-soft 同量级 |

候选投影（Phase 2 需用真实 `inspect_log_file`/`convert_log_file_snapshot`/`materialize_gzip` 实测确认，以下仅按已测分量计算，明确标注为投影）：

- `inspect_log_file` 1.3GB：旧 4048.3564ms 中非 SHA 开销约 4048.3564 − 3773.6023 = 274.75ms；候选约 632.99 + 274.75 ≈ **907.7ms（约 4.46×，目标 ≤1000ms）**。
- `convert_log_file_snapshot` 1.3GB：按代码 4 次全文件 SHA（旧约 4×3.85s≈15.4s，候选约 4×0.633s≈2.53s），非 SHA 开销约 19.09−15.4=3.7s；候选约 **6.2s（约 3.1×）**（含写盘/fsync，待 Phase 2 实测）。
- `file_content_fingerprint` 1.3GB：旧 1.7437ms 中采样哈希 1.7094ms、文件 seek/read 其他开销约 0.034ms；候选约 0.2713+0.034 ≈ **0.306ms（约 5.7×）**。
- 30 个 115KB gz 热缓存 `materialize_gzip`：旧 13.2375ms 中指纹部分 10.4573ms、其他约 2.78ms；候选约 1.6559+2.78 ≈ **4.44ms（约 2.98×，目标 ≥2.5×）**。

运行期正确性冒烟（Phase 1）：候选 `sha2` 0.10.9 与旧实现在空、`abc`、63/64/65B、1MB、70,001B 确定性随机数据及 0/1/63/64/65/127/128/1000 切分流式更新上输出完全一致；`correctness` 输出 `CORRECTNESS ok`，1.3GB 摘要均为 `f893cda0...c0`。

## 候选方案调研与对比

调研方式：`cargo info`/`cargo search`/crates.io API（版本、发布日期、下载量、许可证）、本地 `~/.cargo/registry/src` 源码检查（`sha2-0.10.9/src/sha256.rs`、`sha256/x86.rs`、`core_api.rs`、`Cargo.toml`；`ring-0.17.14/build.rs`、`aws-lc-sys-0.48.0/README.md`、`sha2-asm-0.6.4/Cargo.toml`）、在 `/tmp` 独立项目实测与 musl/Windows 交叉 `cargo check`。

| 方案 | 版本/许可/维护 | 实现与构建要求 | 实测/评估 | 结论 |
|:-----|:-----|:-----|:-----|:-----|
| **RustCrypto `sha2` 0.10.9** | 0.10.9（2025-04-30）；MIT OR Apache-2.0；crates.io 累计下载（crate 级查询 2027-01-01）约 15.7 亿；RustCrypto 官方维护 | 纯 Rust；默认特性仅 `std`；x86/x86_64 内置 `std::arch` SHA-NI intrinsics（`sha`/`sse2`/`ssse3`/`sse4.1`）并用 `cpufeatures` 运行期 CPUID 检测，检测失败回退 `soft`；**aarch64 在未启用 `asm` 时默认 `soft`**（硬件 `sha2` 路径需可选 `asm`/`sha2-asm`，不启用），其他架构 `soft`；无 C/汇编工具链；依赖 `digest 0.10.7`/`cpufeatures 0.2.17`/`generic-array 0.14.7`/`cfg-if`/`version_check 0.9.5` 均已在仓库 `Cargo.lock` | 1.3GB 整块 633.0ms（6.09×）；1MiB 区间 627.7ms；小数据/流式均更快；强制软件路径 3102.0ms（仍较旧 3899.7ms 快 1.24×）；musl 与 windows-gnu `cargo check` 通过 | **采用** |
| RustCrypto `sha2` 0.11.3 | 0.11.3（2026-11-30，0.11.2 已 yank）；MIT OR Apache-2.0；镜像/文档显示 msrv 1.88、edition 2024；默认运行期 SHA-NI + soft，支持 cfg 强制 backend（`sha2_256_backend = "x86-sha"/"soft"` 等） | 纯 Rust；默认 `alloc`/`oid` 特性可 `default-features=false` 去掉；新增 `digest 0.11.3`、`block-buffer 0.12.3`、`crypto-common 0.2.2`、`hybrid-array 0.4.16`、`typenum 1.20.1`、`cpufeatures 0.3.2` 等与现有 `digest 0.10` 并行的第二套依赖；未启用 `asm`，无 C 工具链 | 整块 625.1ms / 1MiB 626.8ms，与 0.10.9 差约 1.3%；强制 soft 3092.9ms；musl/windows 编译通过 | 备选；为避免并行依赖链与额外 lock 变动选 0.10.9；若后续团队统一升级 digest 0.11，仅需更新版本，封装不变 |
| `ring` 0.17.14 | 0.17.14（2025-03-11）；Apache-2.0 AND ISC；维护活跃但版本更新较慢 | `build = "build.rs"`、`links`，源码含大量 C 与 perlasm 汇编（`crypto/.../*.c`、预生成 asm）；构建需 C 编译器/汇编工具链；只为 SHA-256 引入完整密码库与 `untrusted`/`getrandom` 等依赖 | 未选：对 Linux musl 交叉/Windows 单二进制构建引入 C/asm 工具链路径（CI release 使用 musl target，易受交叉编译器影响），体积与依赖面远大于所需；本任务只需 SHA-256 | 不采用 |
| `aws-lc-rs` 1.20.0 / `aws-lc-sys` 0.48.0 | 1.20.0（2026-12-12）；ISC 及多许可组合；AWS 维护 | 依赖 `aws-lc-sys` 的 C/CMake 构建（含 `CMakeLists.txt`/`aws-lc` 源码，可选 bindgen/nasm 等），构建需 cmake/C 工具链；大依赖面 | 未选：构建复杂度最高，显著拖慢 CI/单二进制交叉构建；功能远大于 SHA-256 需求 | 不采用 |
| `sha2-asm` 0.6.4 | 0.6.4（2024-05-07）；MIT；`build = "build.rs"` + build-dependency `cc`；只有压缩函数汇编 | 需要 `cc` 与汇编器；主要服务 sha2 0.10 的可选 `asm` 特性/旧 aarch64 等；官方 `sha2` 0.10.9 默认纯 Rust x86 SHA-NI 已实测 6.09× | 未选：引入 C/汇编工具链与额外 `cc` 依赖，且默认路径无需它 | 不采用 |
| 自研 `std::arch::x86_64` SHA-NI intrinsics + `is_x86_feature_detected!` + 标量 fallback | 标准库 | 需自写 unsafe `#[target_feature(enable="sha,sse2,ssse3,sse4.1")]` 压缩函数、消息调度、状态转换、运行期检测、非 x86 fallback；需自行处理 Stacked Borrows/非对齐加载/大端等细节与持续维护 | 未选：`sha2` 已提供同等算法与上游测试，且本仓库严格遵守“拼好码策略：成熟开源实现优先，自研需证明开源不满足”。实测成熟 crate 已满足 ≥5× 与全部平台/许可/构建要求，自研只会增加正确性与维护风险，无性能收益 | 不采用 |
| 纯标量优化（循环展开/多块调度等） | 现有自研代码 | 无需依赖 | 不可达目标：SHA-256 压缩为顺序依赖，`sha2` 软件 `soft` 已是展开实现，实测 3102–3093ms（仅较旧 3899.7ms 快约 1.24×），远低于 ≥5×；自研 4-way/展开可能略快但仍是软件路径 | 不采用（仅作 fallback 对照参考） |
| 外部 `sha256sum`/OpenSSL 命令 | 系统工具 | 进程启动 + 管道/临时文件 I/O；Windows 无默认 `sha256sum`；无法提供 `Sha256::update/finalize` 流式 API | 未选：跨平台不可用、小数据开销大、无法替换嵌入流式接口 | 不采用 |
| 多线程分片/并行哈希 | — | SHA-256 为 Merkle–Damgård 顺序结构，无法并行计算单条消息摘要；改用 Merkle 树会改变摘要值从而破坏快照/缓存格式 | 未选：语义/格式不兼容且技术上不可行 | 不采用 |
| GPU/专用硬件 | — | 跨平台/部署复杂度与数据拷贝开销 | 未选：不适用于本地单二进制与小块指纹场景 | 不采用 |

### 版本选择理由（0.10.9 vs 0.11.3）

- 二者同源同算法同许可、性能在误差内（0.10.9 633.0ms vs 0.11.3 625.1ms，约 1.3%）；均内置纯 Rust 运行期 SHA-NI 检测与软件 fallback，不依赖 `asm`。
- 0.10.9 的全部传递依赖已存在于当前 `Cargo.lock`（`digest 0.10.7`/`cpufeatures 0.2.17`/`generic-array 0.14.7`/`version_check 0.9.5`/`cfg-if 1.0.5` 来自现有 axum→tungstenite→sha1 等链路），新增仅 `sha2` 一个包条目，避免 `Cargo.lock` 同时存在 `digest 0.10` 与 `digest 0.11`/`block-buffer 0.10` 与 `0.12`/`cpufeatures 0.2` 与 `0.3` 两套版本，减少编译时间与供应链面。
- 风险与缓解：0.10 分支最近补丁为 2025-04，未来安全/优化更新可能只在 0.11；设计保持薄封装，后续升级仅改版本号并跑同一差分/回归测试；若评审更偏好最新主版本，可直接选 0.11.3（相同封装 API、性能量级一致）。
- 两者均已验证 `cargo check --target x86_64-unknown-linux-musl` 与 `x86_64-pc-windows-gnu` 通过（`sha2` + `cpufeatures` 纯 Rust；未启用任何 C/asm 特性）。

## 决策：`sha256.rs` 薄封装

`Cargo.toml`（workspace）：

```toml
[workspace.dependencies]
sha2 = "0.10.9"
```

`crates/loglayer-core/Cargo.toml`：`sha2.workspace = true`。

依赖细节（Q2）：

- 采用 workspace 依赖 + crate 引用，与现有 `serde`/`memchr` 等风格一致；`sha2 = "0.10.9"` 使用 crate 默认特性（`default = ["std"]`，`std = ["digest/std"]`），**不启用** `asm`、`asm-aarch64`、`force-soft`、`force-soft-compact`、`loongarch64_asm`、`oid`、`compress` 等可选特性；不写 `default-features = false`（否则需显式保留 `std` 且与默认等价，保持配置最简）。默认不依赖 `sha2-asm`/`cc`。
- `Cargo.lock` 增量已核对：现有 lock 已含 `digest 0.10.7`、`block-buffer 0.10.4`、`crypto-common 0.1.7`、`generic-array 0.14.7`、`typenum 1.20.1`、`cpufeatures 0.2.17`、`version_check 0.9.5`、`cfg-if 1.0.5`（经现有 axum/tungstenite/sha1 链路）；新增仅 `[[package]] name = "sha2" version = "0.10.9"` 及 `loglayer-core` 的依赖列表加 `sha2`，不引入 `digest 0.11`/`cpufeatures 0.3` 第二套版本，也不出现 `sha2-asm`/`cc`。Phase 2 以 `git diff Cargo.lock` 核对。
- 许可与来源：crates.io `sha2 0.10.9`（RustCrypto，2025-04-30 发布），`MIT OR Apache-2.0`；`digest 0.10.7`/`cpufeatures 0.2.17`/`generic-array 0.14.7` 等既有传递依赖同为 MIT/Apache-2.0；无 GPL/未知许可；由 Cargo.lock 锁定精确版本。

`crates/loglayer-core/src/sha256.rs` 生产实现（Phase 2）：

```rust
//! SHA-256 封装（RustCrypto sha2：运行期 SHA-NI 加速 + 软件 fallback）。

use sha2::Digest;

/// 与旧实现保持完全相同的公开接口与流式语义。
#[derive(Clone)]
pub struct Sha256 {
    inner: sha2::Sha256,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self { inner: sha2::Sha256::new() }
    }

    pub fn update(&mut self, data: &[u8]) {
        self.inner.update(data);
    }

    pub fn finalize(self) -> [u8; 32] {
        let digest = self.inner.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }

    pub fn finalize_hex(self) -> String {
        // 保持既有 64 位小写 hex 输出实现（逐字节 {byte:02x}；新旧共用同一格式化成本）
        let digest = self.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
        }
        out
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize_hex()
}
```

说明：

- 包装层不引入 `unsafe`、不自行做 CPU 检测、不缓存全局状态、不分配额外缓冲；`sha2` 0.10.9 的 `src/sha256.rs` 在 `target_arch = x86/x86_64` 时编译 `x86::compress`：`cpufeatures::new!(shani_cpuid, "sha", "sse2", "ssse3", "sse4.1")` 在运行期通过 CPUID 检测，具备全部特性时调用 SHA-NI intrinsics，否则回退 `soft::compress`；**其他架构（含 aarch64）在未启用 `asm` 特性时默认走纯 Rust `soft`**（0.10.9 的 aarch64 硬件 SHA2 仅在可选 `asm` 特性启用 `sha2-asm` 时编译，不采用该特性以避免 C/汇编工具链；0.11.3 才默认 aarch64 运行期检测）。非 x86/无 SHA-NI 的 `soft` 路径实测输出正确且 1.3GB 3102.0ms 较旧 3899.7ms 快 1.24×，无回退。
- 旧自研标量实现仅保留在同文件 `#[cfg(test)] mod legacy_reference` 作为逐字节差分参考（不参与生产编译/链接/无 production `dead_code` 警告；测试内引用其全部函数；不新增公开 API）；删除生产路径自研压缩函数。
- 不修改 `text_validation.rs`/`source.rs`/`compressed.rs`/宿主/前端/协议/版本号；`finalize_hex` 输出格式与 `sha256_hex` 签名保持不变。

### 公开 API / Clone / Default / 流式语义证据（Q1）

- `sha2::Sha256` 在 0.10.9 中是 `CoreWrapper<CtVariableCoreWrapper<Sha256VarCore, U32, OidSha256>>`（`sha2-0.10.9/src/lib.rs:102`）；`CoreWrapper` `#[derive(Clone, Default)]`（`digest-0.10.7/src/core_api/wrapper.rs:23`），`CtVariableCoreWrapper` `#[derive(Clone)]` 且有 `Default`（调用 `T::new(OutSize)`，`ct_variable.rs:24,130`），`Sha256VarCore` `#[derive(Clone)]` 且包含 `state` 与 `block_len`（`sha2-0.10.9/src/core_api.rs:19-21`）。Phase 1 在 `/tmp/opencode/sha2_api_check` 用 `h.clone()`、`Sha256::default()`、`h.update/finalize` 编译通过（`cargo check --release`、musl、windows-gnu 均通过），证明 `sha2::Sha256` 实现 `Clone`/`Default`。
- 包装层仍用 `#[derive(Clone)]`（克隆内部 `sha2::Sha256`：状态 + 64B `BlockBuffer` 位置/缓冲字节 + `block_len` 全部复制），克隆中间状态后两份副本可分别 `update`/`finalize`，各自等于对应前缀/追加数据的摘要；不会共享可变状态。
- 包装层 **不 derive `Default`**，而是显式 `impl Default for Sha256 { fn default() -> Self { Self::new() } }`，避免依赖内部 `Default` 细节，保证 `Default == new`（与旧实现语义一致）。
- `update(&mut self, data: &[u8])` 直接委托 `Digest::update`：支持任意切片长度/0 字节空切片/多次调用/跨 64B 块边界累积；`finalize(self) -> [u8;32]` 消费 self 并将 `GenericArray<u8, U32>` 复制为 `[u8;32]`（无堆分配）；`finalize_hex(self) -> String` 沿用旧循环逐字节 `write!(out, "{byte:02x}")`，恒为 64 位小写 hex；`sha256_hex` 不变。
- 长度语义：旧实现 `total_len = total_len.wrapping_add(data.len() as u64)`、`bit_len = total_len.wrapping_mul(8)`；`sha2` `Sha256VarCore::update_blocks` 以 `self.block_len += blocks.len() as u64` 累计 64 字节块，`finalize_variable_core` 计算 `bit_len = 8 * (buffer.get_pos() as u64 + bs * self.block_len)`（`core_api.rs:36,62`）。二者均等于消息比特长度模 2^64（模语义相同）；差异仅在 debug 构建超过 2^61 字节时上游 `+=`/`*` 可能触发溢出检查 panic，但 2^61 字节（2 EiB）实际不可分配/不可达；release 构建按模回绕。设计中明确以源码核对 + 可行范围流式差分 + 1.3GB 摘要一致为证据，不伪造 2 EiB 测试。

### Phase 2 代码改动面（planned diff，仍不实现）

仅允许：`crates/loglayer-core/src/sha256.rs`（生产薄封装 + 同文件 `#[cfg(test)]` 旧标量参考/差分测试）、`Cargo.toml`（workspace.dependencies 加 `sha2 = "0.10.9"`）、`crates/loglayer-core/Cargo.toml`（`sha2.workspace = true`）、`Cargo.lock`（仅 `sha2` 新条目）、`docs/BENCHMARKS.md`（末尾最小 append 新小节）。函数改动面：删除生产 `const K`/标量 `Sha256` 字段与 `compress`，保留/实现 `Sha256::{new,update,finalize,finalize_hex}`、`Default`、`Clone`、`sha256_hex`；测试模块新增 `legacy_reference` 与差分/边界/Clone/并发测试。

## 正确性验证与跨平台/构建/安全

### 差分与边界测试（Phase 2 ATDD，先红后绿）

- ATDD 红（明确步骤/证据）：第一步仅在 `crates/loglayer-core/src/sha256.rs` 的 `#[cfg(test)]` 中加入引用 `sha2::{Digest, Sha256 as Sha2Sha256}` 的验收/差分测试（不改 `Cargo.toml`/`Cargo.lock`、不改生产实现），运行 `cargo test -p loglayer-core --lib sha256`，预期因 `unresolved import sha2`（E0432，`use of unresolved module or unlinked crate sha2`）编译失败，保存原始错误输出作为红灯证据；第二步才添加 workspace/core 依赖与薄封装实现，同一命令转绿。差分测试与 legacy 参考只放 `#[cfg(test)]`，生产构建不编译旧标量代码/无 `dead_code` 警告（`cargo check --workspace` 无新增警告）。
- 参考实现：在 `sha256.rs` `#[cfg(test)] mod legacy_reference` 内保留旧标量 `const K`/`compress/update/finalize` 参考版本，与包装层逐字节对拍。
- 覆盖矩阵：
  - 已知向量：空（`e3b0c442...b855`）、`abc`（`ba7816bf...15ad`）、1,000,000 个 `a`（`cdc76e5c...2cd0`）；`finalize_hex` 长度恒 64 且全小写十六进制；`finalize` 字节与 `finalize_hex` 对应。
  - 逐长度：确定性数据长度 0..=130 每个长度（覆盖 `55/56/63/64/65` 等 padding/块边界）、1KiB、1MiB、8MiB；与参考实现逐字节相等（1.3GB 仅基准/冒烟，不作为单测）。
  - 流式任意分片：单段、两段切分点 0/1/63/64/65/127/128/129/1000（小数据覆盖所有切分点）、3+ 段、`update(&[])` 空段、逐字节喂入；中间状态后继续 update；`Clone` 在中间状态（已喂部分块/跨块后）克隆，副本 A 立即 finalize 等于前缀摘要、副本 B 继续 update 后 finalize 等于扩展摘要、互不影响；`Default == new`；`finalize`/`finalize_hex` 消费 `self`（编译期签名不变）。
  - `total_len` 长度计量与 wrap：旧实现按 `total_len.wrapping_add` 与 `bit_len = total_len.wrapping_mul(8)` 计算 64 位比特长度模 2^64；`sha2` 的 `Sha256VarCore` 以 `block_len: u64` 累计 64 字节块并在 finalize 计算 `8 * (buffer_pos + 64 * block_len)`，数学上同为消息比特长度模 2^64（`release` 下按模回绕；`debug` 下超过 2^61 字节才会触发上游溢出检查，实际不可分配/不可达）。无法在单测中分配 2 EiB 验证 wrap，故以源码审查（已核对 `core_api.rs` 第 62 行）与可行范围内流式差分 + 1.3GB 基准摘要一致为依据；不做伪造测试。
  - 并发：多线程各自构造 `Sha256` 同时哈希同一数据结果与参考一致；无共享可变状态。
  - 强制软件 backend：`sha2 0.10.9` 无环境变量/`cfg` 开关，只能通过依赖特性 `force-soft` 启用；**不能**用 `cargo ... -F sha2/force-soft` 从 CLI 启用（Phase 1 实测 `cargo tree -e features -F sha2/force-soft` 未列出该 feature，且不会进入 `force-soft` 分支；只有依赖声明中带 `features = ["force-soft"]` 才生效）。Phase 2 验证方式：创建 `/tmp/opencode/sha256_force_soft` 临时独立项目，同时声明 `loglayer-core = { path = "/mnt/d/Project/loglayer/crates/loglayer-core" }` 与 `sha2 = { version = "0.10.9", features = ["force-soft"] }`（Cargo resolver 2 下同版本普通依赖特性统一，loglayer-core 的 `sha2` 也得到 `force-soft`），调用公开 `loglayer_core::sha256::sha256_hex`/`Sha256` 跑 known vectors 与 1.3GB 摘要（对比期望 `f893cda0...c0`）及 1.3GB 耗时（soft 约 3.1s、硬件约 0.63s，证明确实走 `soft` 分支），记录命令/输出；不修改仓库清单、不新增生产 feature。`cargo test -p loglayer-core --lib sha256` 默认仍覆盖硬件 SHA-NI 路径（本机支持 `sha_ni`），差分用例本身与 backend 无关。
- 集成回归（不改既有断言预期）：
  - `text_validation`：`inspect_log_file` 的 `snapshot.sha256` 等于 `sha256_hex` 对文件全部字节的结果；既有转换测试（含 `outputSha256`/`sourceSha256`、快照不一致/转换期间改写检测、strings 提取、取消清理）全部通过；`convert_log_file_snapshot` 输入预检哈希、转换中 `input_hasher`、输出哈希与 `verify_derived_output` 最终比对在摘要不变下全部一致。
  - `source.rs`：既有 `file_content_fingerprint_matches_shared_sampling_contract` 等通过；新增/扩展断言 `content_fingerprint` 与 `file_content_fingerprint` 对 ≤512KiB 全量与 >512KiB 544KiB 采样输出等于按相同采样规则拼接字节的 `sha256_hex`；采样窗口数量/边界/阈值不变。
  - `compressed.rs`：`source_ids_with_key` 用 `file_content_fingerprint` 内容哈希参与 `hash[..12]` 缓存文件名 `snapshot`；摘要不变 ⇒ 相同 `source_id-snapshot.log` 文件名与缓存命中，旧 `.loglayer/decompressed` 缓存无需迁移/重建且无残留；既有 gzip 缓存/清理/竞态测试保持通过。
  - 既有全部 `cargo test --workspace` 测试（含 `sha256::tests::known_vectors`）。

### 工作区保护与最小改动（Q4）

- Phase 2 **仅允许**修改/新增：`crates/loglayer-core/src/sha256.rs`（含其 `#[cfg(test)]` 测试）、`crates/loglayer-core/Cargo.toml`、根 `Cargo.toml`（仅 `[workspace.dependencies]` 加 `sha2`）、`Cargo.lock`（Cargo 更新仅 `sha2` 条目/依赖边）、`docs/BENCHMARKS.md`（仅末尾最小 append 新小节）。
- **禁止**修改/覆盖/格式化：`source.rs`、`stats.rs`、`text_validation.rs`、`render.rs`、`layers.rs`、`encoding.rs`、`compressed.rs`、`loglayer-local/src/{host,state,display_view,export_view,watch}.rs`、`frontend/**`、`docs/BENCHMARKS.md` 既有第 1–8 轮/Phase 1 内容、`openspec/archive/**`、`openspec/specs/**`、其它 `openspec/changes/**`、`access.rs`、`rpc.rs`、任何版本同步文件（`package.json`/`python/loglayer/__init__.py`/`AGENTS.md` 等）。
- 不新增测试文件（差分/边界测试全部放 `sha256.rs` 的 `#[cfg(test)]`）；不新增 `loglayer-local` 测试/协议/前端改动；不 `git commit`、不升版本、不发布、不 archive、不重跑格式化既有文件。
- 完成后以 `git status --short` 与 `git diff --stat` 核对：除上述白名单文件外，其余第 1–8 轮未提交改动/未跟踪文件保持原样；`Cargo.lock` diff 仅包含 `sha2` 新增包及 `loglayer-core` 依赖项。

### 跨平台 / 构建 / 依赖 / 安全

- Linux musl（发布目标 `x86_64-unknown-linux-musl`）：在 `/tmp/opencode/sha256_eval` 实测 `cargo build --release --target x86_64-unknown-linux-musl` 成功生成静态 ELF；`sha2_api_check` 的 `sha2 0.10.9`（含依赖）`cargo check --target x86_64-unknown-linux-musl` 通过；不调用 `cc`/汇编器，无需 musl-gcc/zig；Docker/CI 构建流程无需变更。
- Windows：`cargo check --release --target x86_64-pc-windows-gnu`（`sha2 0.10.9`）通过；`cpufeatures 0.2.17` 的 x86 检测使用 `core::arch` CPUID 纯 Rust（`src/x86.rs`），不依赖 cmake/nasm/C 工具链；MSVC 目标编译同一纯 Rust 源码（Phase 2 在 CI Windows 上由既有 workflow 验证）。
- 非 x86 / 非 SHA-NI：`sha2` 0.10.9 默认仅在 x86/x86_64 运行期检测 SHA-NI，否则走 `soft`；**aarch64 及其他架构（未启用 `asm`）直接使用纯 Rust `soft`**（不启用需要 `sha2-asm`/`cc` 的 `asm` 特性；若未来需要 aarch64 硬件 SHA2，可另行评估 0.11.x 或启用 asm 的构建影响，不在本轮范围）；包装层无架构条件编译/unsafe。强制软件路径（`soft`）摘要正确且 1.3GB 3102.0ms 较旧 3899.7ms 快约 1.24×，无回退（该测量在 x86_64 上用 `force-soft` 特性编译，走同一 `soft::compress` 实现）。
- 依赖增量：`sha2` 加入 workspace 与 `loglayer-core`；`Cargo.lock` 仅新增 `sha2 0.10.9` 条目（现有 lock 已有 `digest 0.10.7`、`block-buffer 0.10.4`、`crypto-common 0.1.7`、`generic-array 0.14.7`、`typenum 1.20.1`、`cpufeatures 0.2.17`、`version_check 0.9.5`、`cfg-if 1.0.5`）；不启用 `asm`（不引入 `sha2-asm`/`cc`/汇编构建）；默认特性仅 `std`；MSRV 与 edition 2018 兼容当前仓库 rustc 1.101 / CI stable（≥1.88 要求仅 0.11.3 有；0.10.9 更宽松）。
- 许可：`sha2` 为 MIT OR Apache-2.0，与仓库 MIT 兼容；传递依赖同为 MIT/Apache-2.0；无 GPL/未知许可。
- 安全/完整性：SHA-256 算法与摘要输出不变（不是可配置哈希/密码存储），现有 `TextFileSnapshot.sha256`、`ConversionRecord` 哈希、gzip 缓存文件名快照、内容指纹、工作区缓存均保持兼容，无需数据迁移/缓存失效；包装层无 `unsafe`，unsafe intrinsics 均封装在 RustCrypto 上游并有上游测试与广泛使用；SHA-256 不涉及密钥时序侧信道；不新增日志/调试输出/持久化字段。
- 供应链/升级风险：RustCrypto 官方 crate（crates.io 查询 `sha2` 累计下载约 15.7 亿、0.10.9 于 2025-04-30 发布、0.11.3 于 2026-11-30 发布）；`Cargo.lock` 固定 0.10.9，不会自动漂移到 0.11；0.10 分支补丁频率低于 0.11 是已记录风险，封装层隔离使升级只需改版本并重跑差分/回归/基准；CI/Docker/musl/Windows 构建流程无需改配置（纯 Rust，无新构建工具/系统库依赖）。
- 跨平台命令/结果（Phase 1 实测，Q2）：
  - `x86_64-unknown-linux-musl`：本机已安装该 target；在 `/tmp/opencode/sha256_eval` 执行 `cargo build --release --target x86_64-unknown-linux-musl` 成功生成静态 ELF（1.5M），在 `/tmp/opencode/sha2_api_check` 执行 `cargo check --release --target x86_64-unknown-linux-musl` 通过（sha2 0.10.9 含全部传递依赖）。
  - Windows GNU：本机原本无 Windows target，调研时执行 `rustup target add x86_64-pc-windows-gnu` 后 `cargo check --release --target x86_64-pc-windows-gnu` 通过（sha2 0.10.9 纯 Rust + `cpufeatures` 使用 `core::arch::x86_64::__cpuid`/`__cpuid_count`，见 `cpufeatures-0.2.17/src/x86.rs`）；**本机未安装/未实测 `x86_64-pc-windows-msvc` target**，MSVC 使用同一纯 Rust 源码，由 Phase 2 的 CI Windows job 实际编译验证。
  - 硬件检测路径：x86/x86_64 Linux（gnu/musl）与 Windows 均由 `cpufeatures 0.2.17` 运行期 CPUID 检测 `sha+sse2+ssse3+sse4.1`（cast 到 `x86::compress` 内 `shani_cpuid::get()`），失败回退 `super::soft::compress`；无需编译期 `-C target-feature=+sha`，同一二进制可在有/无 SHA-NI CPU 运行。

## 性能目标与回归口径

- 同机同轮 release（1 次预热 + 至少 3 轮中位数；记录每次原始值、命令、环境、页缓存热状态；测试期间不 drop caches，旧/新二进制同轮交替或顺序同轮执行）：
  - 1.3GB 整块/1MiB/64KiB/4KiB 分块：新实现相对同轮旧实现 **≥5×**（目标 ≤770ms；Phase 1 候选实测 626.5–677.7ms，5.74–6.12×；按预期 Phase 2 复测在 620–660ms 区间）。
  - `inspect_log_file` 1.3GB：相对旧基线 4048.4ms **≥4×（目标 ≤1000ms；Phase 1 投影约 907.7ms）**，Phase 2 实测并记录原始值。
  - `convert_log_file_snapshot` 1.3GB：相对旧基线 19093.7ms 显著下降（按代码路径 4 次全文件 SHA 估算约 6.2s / ~3×，含写盘/fsync，Phase 1 基线已 3 轮实测 `[19142.871, 19093.707, 18942.909]`）。Phase 2 优先按同一口径测 1.3GB（每轮删除输出目录；本机磁盘 866GiB 空闲、内存 11GiB，1.3GB 转换每轮约 6–19s，安排 1 次预热+3 轮约 1–2 分钟）；**若因时间/磁盘限制无法完成 1.3GB 多轮，则降级测中等 fixture（如 64–256MB，由 `large_test.log` 截取生成，记录生成命令）同轮旧/新 ≥3 轮 + 直接测量 SHA 分量（整块 hash 次数×单次耗时）并明确标注 fixture 尺寸、未跑 1.3GB 多轮及原因，禁止伪造/混用数字**。
  - `file_content_fingerprint` 1.3GB：544KiB 采样哈希相对旧 1.7094ms ≥5×（目标 ≤0.4ms；实测哈希 0.2713ms）；整调用相对旧 1.7437ms ≥5×（投影约 0.306ms）。**固定开销量化**：旧整调用 1.7437ms − 旧 544KiB hash 1.7094ms = 约 0.0343ms（34.3µs）为 `File::open`+metadata+33 次 16KiB `seek/read_exact` 固定开销（约 2.0%）；sha2 后 hash 0.2713ms，固定开销约 34.3µs 占总耗时约 0.3056ms 的 11.2%，hash 仍约占 88.8%——即 sha2 下固定 seek/read 开销占比上升但尚不主导；本轮不优化该 I/O（只替换 SHA），Phase 2 以真实 `file_content_fingerprint` 实测确认。
  - 30 个 115KB gz 热缓存 `materialize_gzip`：相对旧 13.2375ms **≥2.5×（目标 ≤5.3ms；投影约 4.44ms）**。按实测拆分：旧每文件指纹 10.4573/30=348.6µs（其中 hash 10.3730/30≈345.8µs），非指纹开销 (13.2375−10.4573)/30≈92.7µs/文件；sha2 后每文件 hash 1.6559/30≈55.2µs，投影每文件约 147.9µs，30 文件约 4.44ms（非指纹固定开销占约 63%）；Phase 2 以真实 `materialize_gzip` 30 热缓存实测。
  - 小数据/空/流式分段/软件 fallback 不回退：小数据 `sha256_hex` 1KiB 354.9→85.4ms（4.15×）、空 50.3→33.9ms、3B 53.4→37.0ms、63/64/65B 约 1.8×；流式 1MiB 分段（1/63/64/65/1023B）旧 60.9–129.5ms → 新 9.9–44.4ms；强制软件 fallback 3899.7→3102.0ms（1.24× 更快）。所有路径均不得显著回退（同轮对比允许 ≤10% 噪声，预期全部更快）。
  - 不使用绝对耗时阈值作为单元测试断言；性能验收通过上述基准复测与 `docs/BENCHMARKS.md` 记录完成。
- Phase 2 实测命令/口径（临时独立项目 `/tmp/opencode/sha256_bench_p2` path 依赖 `crates/loglayer-core`；实现前先把未修改的旧二进制/测试程序复制到 `/tmp/opencode/sha256_old` 供同轮对照）：
  1. 变更 `sha256.rs` 前：在 `/tmp/opencode/sha256_bench_p2` 构建 `--release`，保存旧版本 benchmark 二进制 `/tmp/opencode/sha256_bench_old`，跑 `big|chunks|small|inspect|fingerprint|convert` 记录基线（或复用 Phase 1 已记录数字；同轮对比优先）。
  2. 实现后：重新构建同一临时项目为 `/tmp/opencode/sha256_bench_new`，以相同 fixture/参数跑 `big|chunks|small|inspect|fingerprint|convert`；每项预热 1 次后 3 轮（small/fingerprint 30 gz 为 5 轮，1.3GB fingerprint 10 轮）取中位数并保存原始 stdout。
  3. 强制软件路径：按上文临时项目 `/tmp/opencode/sha256_force_soft` 运行 known vectors + 1.3GB 摘要/耗时（预期约 3.1s）。
  4. `cargo test -p loglayer-core --lib sha256`（硬件路径）与 `cargo test --workspace` 回归；基准不写成单测。
- `docs/BENCHMARKS.md` 最小 append：保留既有第 1–8 轮与 Phase 1 基线小节内容不覆盖/不编辑/不格式化；Phase 2 在文件末尾新增实现后结果小节，追加同轮 `inspect_log_file`/convert/fingerprint/30 gz 新旧原始值、命令与环境（如 convert 降级测中等 fixture 需明确说明）；临时基准项目/fixture 在 Phase 2 结束前清理、不入库。

## 对抗式复核（先假设方案有错）

1. **摘要若有一字节差异会静默破坏快照/缓存/转换记录**：已用旧标量参考实现做长度 0..=130 全边界 + 多段流式差分、known vectors、1.3GB 摘要一致、强制软件路径一致，并依赖既有 `text_validation`/`source`/`compressed` 回归；集成测试锁定 `inspect_log_file`/转换记录/指纹/gzip 缓存路径。
2. **gzip 缓存 key 依赖 `file_content_fingerprint`**：摘要不变则 `source_ids_with_key` 文件名快照不变，旧 `.loglayer/decompressed` 缓存继续命中，无残留/重建；既有 gzip 缓存/清理/并发测试保持通过。
3. **`convert_log_file_snapshot` 多重哈希竞态校验**：预检 `input_hash`、转换 `input_hasher`、输出 `output_sha256` 与 `verify_derived_output` 都走同一 `Sha256` 包装，摘要一致；转换期间改写/截断/取消/输出校验测试保持通过。4 次全文件哈希较审计的 3 次估算更多，是 Phase 2 实测 convert 耗时的基线依据。
4. **`finalize` 多次调用/克隆/默认值语义**：包装层 `finalize(self)` 仍消费 self；`Clone` 派生保证副本独立；`Default` 调 `new()`；测试覆盖 clone 后各自更新及空 update 序列。
5. **长度/大文件/wrap**：`sha2` 以 `block_len: u64` + 64 位比特长度计算，与旧 `total_len.wrapping_add`/`wrapping_mul(8)` 模 2^64 等价（`core_api.rs` 核对）；超过 2^61 字节在 debug 构建的溢出检查不可达，release 等同规范回绕；不伪造不可行测试，以源码审查+可行范围差分+1.3GB 实测为依据。
6. **跨平台/构建约束**：`sha2` 0.10.9 默认路径纯 Rust（`asm` 未启用），musl 静态构建与 windows-gnu check 实测通过；无 C/asm 编译脚本，不影响现有 CI/Docker/Windows 单二进制构建；x86/x86_64 无 SHA-NI 走 `soft`，其他架构（含 aarch64）默认走 `soft`，强制软件路径实测无回退；MSVC 未在本机实测，由 CI Windows 验证（如实记录）。
7. **依赖与维护风险**：0.10.9 旧于 0.11.3，但复用现有 `digest 0.10` 依赖链、避免第二套版本；已记录 0.11.3 备选（性能相同、封装不变），后续升级成本低；许可证 MIT OR Apache-2.0 兼容，crates.io 成熟度高（约 15.7 亿累计下载）；CI/Docker/musl/Windows 不需要新构建工具或系统依赖。
8. **安全与副作用**：不修改算法/协议/持久化，现有摘要兼容无需迁移（`source_ids_with_key` 缓存文件名快照继续命中）；包装层无 unsafe/全局状态/日志/额外分配；多线程调用彼此隔离；不改变任何错误路径或文件 I/O 行为。
9. **小数据/软件 fallback 回退**：实测所有小数据、流式分段、强制软件路径均更快（`finalize_hex` 格式化成本保持不变但总耗时仍低于旧实现）；无新增每调用分配。
10. **范围与既有工作区**：Phase 1 未修改任何生产/测试代码、`Cargo.toml`/`Cargo.lock`、版本号、`access.rs`/`rpc.rs`、其它 OpenSpec；Phase 2 仅改 `sha256.rs`（含测试）、两个 `Cargo.toml`、`Cargo.lock`、末尾最小 `docs/BENCHMARKS.md` append（新增小节不编辑 Phase 1/既有内容），不覆盖第 1–8 轮未提交改动；详见“工作区保护与最小改动（Q4）”。
11. **`force-soft` 启用方式教训**：CLI `-F sha2/force-soft` 不会启用依赖特性（已用 `cargo tree -e features` 验证）；Phase 2 必须通过临时独立项目依赖声明 `features = ["force-soft"]` 验证软件路径，以免误把硬件路径当软件路径测得。另控制 `fixed seek/read` 占比：sha2 后 544KiB 指纹中固定 I/O 开销约 34.3µs 占约 11%（hash 仍约 89%），30 gz 热缓存中非指纹固定开销占约 63%（受文件系统/每文件 open/锁等影响），均如实记录为本轮不优化项。
12. **`Clone`/`Default` 证据**：已从 `digest-0.10.7` 源码核对 `CoreWrapper`/`CtVariableCoreWrapper`/`Sha256VarCore` 的 `Clone` 派生与内部字段；包装层 `Default` 显式调 `new()`，不依赖内部 `Default`；中间状态 Clone 分别 finalize 的语义纳入 Phase 2 单测。
