## Why

`crates/loglayer-core/src/sha256.rs` 目前是自研纯标量 SHA-256 实现，`Sha256::update/finalize` 在 1.3GB 连续 mmap（`/tmp/opencode/large_test.log`，1,311,409,579 字节 / 22,919,353 行）实测 3.77–3.90s（约 341 MiB/s），而本机 CPU 支持 `sha_ni`。真实调用链上：

- `text_validation::inspect_log_file`（`compute_hash=true` 全文件快照哈希；`InspectTextFile` RPC / `InvalidLogFileDialog` 重新检查触发）1.3GB 实测中位 4048.4ms，其中约 3.77s 为 SHA-256。
- `convert_log_file_snapshot` 对 1.3GB 输入实测中位 19.09s；代码路径对同一输入/输出共做 4 次全文件 SHA（预检输入、转换输入、转换输出、`verify_derived_output` 输出校验），审计按约 3 次估算约 11.5s 为 SHA。
- `source.rs::file_content_fingerprint`（采样 544KiB/大文件；供 `open_validated`、watch、导出一致性基线、gzip 解压缓存 `compressed.rs::source_ids_with_key` 复用）在 1.3GB 上 1.55–1.74ms/次；30 个约 115KB `.gz` 热缓存 `materialize_gzip` 中位 12.15–13.24ms，其中 10.27–10.46ms（约 79–85%）是该指纹 SHA。

本机实测 RustCrypto `sha2` 0.10.9（纯 Rust、默认运行期检测 x86 SHA-NI + 软件 fallback）对同一 1.3GB mmap 全量哈希中位 633.0ms（较旧实现 3853.3ms 加速 6.09×），同轮 `inspect_log_file` 预计约 0.91s；且 `sha2` 的传递依赖（`digest 0.10.7`、`cpufeatures 0.2.17`、`generic-array 0.14.7`、`cfg-if`、`version_check`）均已存在于当前 `Cargo.lock`（经 axum/tungstenite/sha1 链路），新增仅 `sha2` 本身。按“拼好码策略：优先成熟开源实现”，应以成熟 crate 替换自研标量实现，避免自研 unsafe intrinsics 与维护风险，同时保持输出 64 位小写 hex、流式 `new/update/finalize/finalize_hex` 语义、协议/快照/缓存格式与全部既有功能完全不变。

## What Changes

- 新增 workspace 依赖 `sha2 = "0.10.9"`（RustCrypto，MIT OR Apache-2.0，纯 Rust；默认特性仅 `std`，**不启用** `asm`/`force-soft`/`oid` 等可选特性，不引入 C/汇编工具链与 `cc` 构建依赖）；`crates/loglayer-core/Cargo.toml` 引用 `sha2.workspace = true`。`Cargo.lock` 仅新增 `sha2` 包条目及 `loglayer-core` 依赖边（`digest 0.10.7`/`cpufeatures 0.2.17`/`generic-array 0.14.7`/`block-buffer 0.10.4`/`crypto-common 0.1.7`/`typenum 1.20.1`/`version_check 0.9.5`/`cfg-if 1.0.5` 已存在，避免并行引入 `digest 0.11` 第二套依赖链；0.11.3 作为备选已验证性能相同，见 design.md）。
- `crates/loglayer-core/src/sha256.rs` 重写为 `sha2::Sha256` 的薄封装：保持 `pub struct Sha256`（`Clone`/`Default`/`new`/`update`/`finalize`/`finalize_hex`）与 `pub fn sha256_hex` 的签名、消费式 `finalize` 语义、64 位小写 hex 输出与任意分片流式行为；`Clone` 克隆内部完整中间状态（状态+缓冲+长度）并可分别 finalize，`Default` 显式调 `new()`；不新增公开 API/字段/依赖特性，不在包装层引入 `unsafe`、全局状态、缓存或热路径日志。删除生产路径中的自研标量压缩实现，仅在 `#[cfg(test)] mod legacy_reference` 保留旧标量参考实现用于差分对拍（无 production `dead_code` 警告）。
- 新增/扩展核心单测（ATDD 先红后绿，全部放 `sha256.rs`）：已知向量、长度 0..=130 逐字节长度、1KiB/1MiB/8MiB 确定性数据、任意分片（0/1/63/64/65/127/128/129 及多段/空 update）、中间状态 `Clone` 后独立 finalize、`Default == new`、输出小写 64 位 hex；与 `#[cfg(test)]` 旧标量参考实现逐字节对拍；先仅加引用 `sha2` 的验收/差分测试运行确认 E0432 依赖缺失编译失败（红），再加依赖与封装转绿。既有 `text_validation`/`compressed`/`source` 哈希与快照/转换/gzip 缓存测试作为输出不变的集成回归门槛。强制软件 backend 以临时独立项目声明 `sha2 = { version = "0.10.9", features = ["force-soft"] }` 验证（`-F sha2/force-soft` CLI 不生效），与硬件路径摘要一致。不写脆弱绝对耗时单测。
- 性能验证：同机同轮 release 下对 1.3GB mmap（整块、1MiB、64KiB、4KiB 分块）、小数据/空/流式分段、`inspect_log_file`、`file_content_fingerprint`、30 个 115KB gz 热缓存 `materialize_gzip`、`convert_log_file_snapshot` 复测旧/新中位数；确认 1.3GB 哈希相对旧实现 ≥5×、inspector/fingerprint/gzip 热缓存/convert 明显下降且小数据/软件 fallback 不回退；将环境、命令、原始数字最小追加到 `docs/BENCHMARKS.md` 末尾新小节（保留既有第 1–8 轮与 Phase 1 基线内容），临时基准项目/fixture 在 Phase 2 结束前清理；convert 若无法完成 1.3GB 多轮则降级测中等 fixture + 直接 SHA 分量并明确说明，不伪造。
- 不新增功能、不改协议/生成类型/前端/持久化/缓存格式、不升版本、不发布、不归档、不 commit；Phase 2 仅允许改动白名单文件（`sha256.rs`、根/核心 `Cargo.toml`、`Cargo.lock`、`docs/BENCHMARKS.md` 末尾 append），不回滚/覆盖/格式化第 1–8 轮未提交改动，不触碰 `access.rs`/`rpc.rs` 与既有其它 OpenSpec 变更。

## Capabilities

### New Capabilities

- `sha256-hash-acceleration`: 定义 SHA-256 封装的公开 API/输出/流式与长度语义逐字节等价、全部哈希调用链（快照/转换/指纹/gzip 缓存）结果不变、跨平台/构建/依赖约束、ATDD 差分验证与 1.3GB 性能/无回退口径。

### Modified Capabilities

无。

## Impact

- 核心：`crates/loglayer-core/src/sha256.rs`（薄封装 + 仅测试旧标量参考 + 差分/边界测试）、`crates/loglayer-core/Cargo.toml`（新增 `sha2` 依赖）。
- 工作区：`Cargo.toml`（`[workspace.dependencies]` 新增 `sha2 = "0.10.9"`）、`Cargo.lock`（仅新增 `sha2` 条目，Phase 2 由 Cargo 更新）。
- 文档/基准：`docs/BENCHMARKS.md` 最小 append（已记录 Phase 1 基线与候选证据，Phase 2 复测后追加实现结果）。
- 明确不变：`text_validation.rs`/`source.rs`/`compressed.rs`/宿主与前端/协议/生成的 RPC 类型/持久化格式/版本号；`access.rs`/`rpc.rs` 与其它既有 OpenSpec 变更不触碰。
