# sha256-hash-acceleration Specification

## Purpose
TBD - created by archiving change optimize-sha256-acceleration. Update Purpose after archive.
## Requirements
### Requirement: SHA-256 公开 API、输出与流式语义保持逐字节等价

`crates/loglayer-core/src/sha256.rs` 的 `Sha256`（`Clone`、`Default`、`new`、`update(&mut self, &[u8])`、`finalize(self) -> [u8; 32]`、`finalize_hex(self) -> String`）与 `sha256_hex(&[u8]) -> String` MUST 保持与旧实现完全相同的公开签名、消费式 `finalize` 语义与 64 位小写十六进制输出；实现 MUST 以成熟 RustCrypto `sha2` crate 为后端（`sha2::Sha256` 已实现 `Clone` 与 `Default`，包装层 `#[derive(Clone)]` 克隆内部完整状态、`Default` 显式调用 `new()` 以保证 `Default == new`），旧标量参考仅保留在 `#[cfg(test)]` 模块且不产生 production `dead_code` 警告；不得在包装层新增 `unsafe`、全局可变状态、缓存、热路径日志或公开 API/字段。

#### Scenario: 已知向量与 64 位小写 hex 输出

- **WHEN** 对空字节、`b"abc"`、1,000,000 个 `b'a'` 以及确定性数据调用 `sha256_hex`、`Sha256::update + finalize`、`Sha256::update + finalize_hex`
- **THEN** `sha256_hex(b"") == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"`、`sha256_hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"`、1,000,000 个 `a` 为 `"cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"`；所有 `finalize_hex` 输出长度恒为 64 且仅含 `[0-9a-f]`，与 `finalize()` 字节逐字节对应
- **AND** 输出与 `#[cfg(test)]` 保留的旧标量参考实现逐字节相等

#### Scenario: 边界长度、任意分片流式与状态语义

- **WHEN** 对确定性数据覆盖长度 0..=130 每个长度（含 55/56/63/64/65 padding/块边界）、1KiB/1MiB/8MiB，并以单段、两段（切分点 0/1/63/64/65/127/128/129/1000 及小数据所有切分点）、3+ 段、`update(&[])` 空段与逐字节喂入方式调用 `update` 后 `finalize`/`finalize_hex`
- **THEN** 所有方式得到的摘要/hex 与旧标量参考实现对同一完整字节串的结果逐字节相等；空输入与块边界不 panic
- **AND** `Default::default()` 与 `new()` 初始状态一致；`Clone` 可在中间状态（已喂部分块/跨块/带缓冲字节后）克隆，副本 A 立即 `finalize` 等于此前缀摘要、副本 B 继续 `update` 后 `finalize` 等于扩展摘要且互不影响；`finalize`/`finalize_hex` 仍消费 `self`（签名/编译期检查不变）

#### Scenario: 大文件/长流与 64 位长度计量保持 SHA-256 规范等价

- **WHEN** 对流式分块喂入 1MiB/8MiB/1.3GB 级数据（基准场景）以及任意分段（含 4KiB/64KiB/1MiB/整块）计算摘要
- **THEN** 摘要与旧标量实现及已知 1.3GB fixture 摘要完全一致；`sha2` 以 `block_len: u64` 累计块并计算 64 位比特长度模 2^64，与旧 `total_len.wrapping_add`/`wrapping_mul(8)` 语义等价（源码审查核对 `core_api.rs`；2^61 字节 wrap 不可实际分配，不伪造不可行测试）
- **AND** 多线程各自独立构造 `Sha256` 同时哈希同一数据的结果与参考一致，无共享可变状态/竞态

### Requirement: 哈希调用链结果不变（快照、转换、指纹、gzip 缓存）

替换后端后，`text_validation.rs` 快照/转换、`source.rs` 内容指纹、`compressed.rs` gzip 缓存等全部调用点 MUST 产生与旧实现完全相同的摘要与持久化/缓存语义，不需要迁移/失效任何 `.loglayer` 数据或缓存。

#### Scenario: 检查快照与转换记录哈希一致

- **WHEN** 对本地文件（含 1.3GB 大文件与合法/非法/二进制样本）调用 `inspect_log_file`，并对合法/可转换样本执行 `convert_log_file_snapshot`（含输出校验、`strings` 提取、快照不一致/转换期间改写/取消/清理分支）
- **THEN** `TextInspection.snapshot.sha256` 等于 `sha256_hex(file_bytes)`；转换记录 `sourceSha256`/`outputSha256` 与旧实现/既有测试预期一致；输出文件严格校验与 `verify_derived_output` 哈希比对通过；既有转换/快照/取消/清理测试保持绿色
- **AND** 失败/取消路径不写残留文件、不改变错误变体与 RPC 载荷（仅哈希后端替换，不改 `text_validation.rs` 逻辑）

#### Scenario: 内容指纹与 gzip 热缓存路径摘要一致

- **WHEN** 对 ≤512KiB 文件与 1.3GB 大文件调用 `content_fingerprint`/`file_content_fingerprint`，并对 30 个约 115KB `.gz` 执行 `materialize_gzip` 热缓存复用
- **THEN** 摘要等于按既有采样规则（≤512KiB 全量；大文件首尾 16KiB + 31 个均匀 16KiB 窗口，共 544KiB）拼接字节后的 `sha256_hex`；摘要值域仍为 64 位小写 hex；gzip 缓存 key/派生文件名快照与旧实现一致（`source_ids_with_key` 的 `hash[..12]` 不变 ⇒ 旧 `.loglayer/decompressed` 缓存继续命中，无需迁移/重建/无残留）
- **AND** 既有 `source.rs::file_content_fingerprint_matches_shared_sampling_contract`、gzip 并发/损坏/清理/缓存一致等测试保持通过；不修改采样阈值/窗口数量/哈希输入顺序；544KiB 采样固定 `open`+33 次 `seek/read_exact` 开销（约 34.3µs）在 sha2 后约占整调用 11%（hash 仍约 89%），如实记录不优化

### Requirement: 跨平台、构建与依赖约束（不引入 C/汇编工具链）

实现 MUST 仅使用纯 Rust `sha2` 依赖（`sha2 = "0.10.9"` workspace 依赖，由 `loglayer-core` 引用；默认特性仅 `std`，不启用 `asm`/`force-soft`/`oid` 等可选特性、不引入 `sha2-asm`/`cc`/C/汇编工具链），在 Linux musl 静态单二进制、Windows 与不支持 SHA-NI/非 x86_64 的平台保持正确并可构建；许可证与安全/范围约束保持。

#### Scenario: 依赖增量与构建目标

- **WHEN** 将 `sha2 = "0.10.9"` 加入 workspace 依赖并由 `loglayer-core` 引用，运行默认、`x86_64-unknown-linux-musl`、Windows 目标检查与 `cargo check --workspace`
- **THEN** `Cargo.lock` 仅新增 `sha2` 包条目及 `loglayer-core` 依赖列表中的 `sha2`（复用既有 `digest 0.10.7`/`block-buffer 0.10.4`/`crypto-common 0.1.7`/`cpufeatures 0.2.17`/`generic-array 0.14.7`/`typenum 1.20.1`/`version_check 0.9.5`/`cfg-if 1.0.5`，不并行引入 `digest 0.11`/`cpufeatures 0.3` 第二套版本、不出现 `sha2-asm`/`cc`）；`cargo check --target x86_64-unknown-linux-musl` 与 `x86_64-pc-windows-gnu` 通过（MSVC 本机未装 target，由 CI Windows 验证并如实说明）；无 C/汇编构建步骤，Docker/CI/发布单二进制构建流程无需改动
- **AND** 许可证为 MIT OR Apache-2.0，与仓库 MIT 兼容；不修改协议/生成类型/前端/持久化格式/版本号；不回滚/覆盖第 1–8 轮未提交改动、不触碰 `access.rs`/`rpc.rs`/其它 OpenSpec

#### Scenario: 非硬件路径与强制软件 backend 正确

- **WHEN** 在不支持 SHA-NI 的 x86/x86_64、或非 x86_64（sha2 0.10.9 未启用 `asm` 时默认走纯 Rust `soft`，含 aarch64）运行 SHA-256 已知向量/差分测试与 1.3GB 哈希基准；并通过临时独立项目同时声明 `loglayer-core` path 依赖与 `sha2 = { version = "0.10.9", features = ["force-soft"] }`（Cargo 特性统一；CLI `-F sha2/force-soft` 不生效）启用软件 backend
- **THEN** 软件 fallback 摘要与硬件路径/旧实现逐字节一致；1.3GB 哈希相对旧实现不回退（Phase 1 实测强制 `force-soft` 软件路径 3102.0ms 较旧 3899.7ms 更快 1.24×，且约为硬件路径 633.0ms 的 4.9 倍耗时，证明软件路径实际生效）；包装层无任何架构条件编译/unsafe/运行期检测代码，全部由 `sha2` 上游 `cpufeatures` 运行期 CPUID 检测与 `soft` 回退处理

### Requirement: ATDD 差分验证与性能目标（无脆弱绝对耗时单测）

必须按 ATDD 先写验收/差分测试并确认红灯，再接入依赖与封装实现；单元测试 MUST NOT 写绝对耗时阈值断言；性能通过同机同轮可复现基准与 `docs/BENCHMARKS.md` 记录验证。

#### Scenario: ATDD 红绿与测试门槛

- **WHEN** Phase 2 在实现前仅向 `crates/loglayer-core/src/sha256.rs` 的 `#[cfg(test)]` 新增引用 `sha2` crate 的差分/边界/验收测试（不改 `Cargo.toml`/`Cargo.lock`/生产实现），运行 `cargo test -p loglayer-core --lib sha256`
- **THEN** 第一步因缺少 `sha2` 依赖编译失败（E0432 `unresolved import sha2` / `use of unresolved module or unlinked crate sha2`，保存原始错误作为红灯证据）；第二步接入 `sha2 = "0.10.9"` 与薄封装后同一命令通过（硬件 SHA-NI 路径）、临时独立项目 forced-soft 软件路径摘要一致、既有 `cargo test --workspace` 全部通过（绿）；测试不包含耗时阈值断言，旧标量参考仅 `#[cfg(test)]` 且无 production `dead_code` 警告
- **AND** 既有测试预期不被修改，不新增生产测试钩子/危险 unsafe/热路径日志；`inspect_log_file`/转换/指纹/gzip 路径结果逐字段一致；仅修改白名单文件（`sha256.rs`、`Cargo.toml`、`crates/loglayer-core/Cargo.toml`、`Cargo.lock`、`docs/BENCHMARKS.md` 末尾 append），不触碰 `access.rs`/`rpc.rs`/其它既有 OpenSpec/第 1–8 轮未提交改动

#### Scenario: 1.3GB 与调用链性能达标且小数据/软件路径不回退

- **WHEN** 在固定环境（WSL2 Linux x86_64 支持 `sha_ni`，release，`/tmp/opencode/large_test.log` 1,311,409,579 字节，1 次预热后 ≥3 轮中位数，记录原始值/命令/环境/页缓存热状态）同轮对比旧实现与 `sha2` 0.10.9 封装
- **THEN** 1.3GB 整块/1MiB/64KiB/4KiB 分块哈希相对旧实现 ≥5×（目标 ≤770ms；Phase 1 候选 632.99/627.72/677.73/626.50ms 对比同轮旧 3853.34/3829.17/3889.35/3833.00ms，5.74–6.12×）；`inspect_log_file` 目标 ≥4×（基线 4048.4ms → 目标 ≤1000ms，Phase 1 投影约 907.7ms）；`convert_log_file_snapshot` 相对基线 19093.71ms（3 轮原始值 [19142.871, 19093.707, 18942.909]）显著下降（4 次全文件 SHA 估算约 6.2s；Phase 2 优先 1.3GB 实测，若时间/磁盘受限则测 64–256MB 中等 fixture 同轮旧/新 + 直接 SHA 分量并明确标注原因/fixture 尺寸，不得伪造）；`file_content_fingerprint` 1.3GB 544KiB 采样哈希 ≥5×（基线 1.7094ms → 候选 0.2713ms；整调用 1.7437ms → 投影约 0.306ms，固定 seek/read 约 34.3µs 占约 11%）；30 个 115KB gz 热缓存 `materialize_gzip` ≥2.5×（基线 13.2375ms → 投影约 4.44ms，非指纹固定开销约占 63%）
- **AND** 小数据/空/流式分段/强制软件 fallback 不回退（Phase 1 实测 `sha256_hex` x100k 3B 53.4→37.0ms、1KiB 354.9→85.4ms、流式 1MiB 分段 60.9–129.5→9.9–44.4ms、`force-soft` 3899.7→3102.0ms 均更快或噪声内）；环境/命令/原始数字（含 Phase 2 实测 `inspect_log_file`/convert/fingerprint/30 gz）末尾最小 append 到 `docs/BENCHMARKS.md` 新小节，保留既有第 1–8 轮与 Phase 1 基线内容；临时基准项目/fixture 清理不入库

