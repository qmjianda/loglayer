## Why

`crates/loglayer-core/src/encoding.rs` 的编码归一化位于所有逐行解码/行内容裁剪热路径的最内层：

- `alias_key`（约 L30-32）执行 `value.trim().to_lowercase().replace(['_', '-', ' '], "")`，每次调用至少 2 次堆分配（`to_lowercase` 的 `String` 与 `replace` 的 `String`）；
- `normalize_encoding`（约 L34-69）每次调用 `alias_key` 后再线性遍历 `SUPPORTED_ENCODINGS`；
- `trim_line_cr`（约 L81-102）每行调用 `normalize_encoding`；
- `decode_cow`（约 L111-118）每行调用 `normalize_encoding`；
- `SourceFile::decode_cow`（`source.rs`）先后调用 `trim_line_cr` 与 `encoding::decode_cow`，一次逐行解码触发 2 次 `normalize_encoding`（UTF-8 下每行 4 次堆分配）。

该路径被 `stats.rs`、`time_index.rs`、`layers.rs`（FILTER/LEVEL/JSON/时间过滤、TRANSFORM、`count_log_levels`）、`search.rs`、`source.rs latest_timestamp`、状态/显示行解码、workspace search 的 `trim_line_cr` 等反复调用。在 `/tmp/opencode/large_test.log`（1.3GB / 22,919,353 行 / UTF-8）上，单线程 `SourceFile::decode_cow` 遍历全部行实测中位数约 **2.46s**，而等价的直接 `\n` 切分 + 去尾 CR + `String::from_utf8_lossy` 基线约 **0.81s**（约 3.0×）；其中 `trim_line_cr` 单项与两次 `normalize_encoding` 的归一化/分配成本占主要部分。

本次只做性能优化：让编码归一化与逐行 trim/decode 对所有既有输入保持逐字节/逐结果等价，同时消除热路径的每行堆分配与线性扫描；不新增功能、不改语义、不改公开 API/协议/前端/依赖/版本号。

## What Changes

- 在 `encoding.rs` 内实现**无分配的编码规范化与分派**：
  - 先 `name.trim()` 再判定 `trimmed.is_ascii()`：对 ASCII 输入按既有归一化规则（ASCII 小写 → 只跳过 `_`/`-`/空格，跳过的分隔符不占栈缓冲）在不构造 `String` 的情况下匹配静态别名表（36 个唯一键，按旧 match 顺序）并返回 `&'static str` canonical id；超长保留字节直接 `None` 不 panic/不截断误命中；非 ASCII 输入回退到旧 `alias_key` 逻辑，保证 `to_lowercase` Unicode 展开与 `trim` Unicode 空白语义完全一致。
  - 去掉 `normalize_encoding` 中对 `SUPPORTED_ENCODINGS` 的重复线性查找（静态别名表只映射到已支持 canonical id）；保留返回类型与对所有未知/空输入返回 `None` 的行为。
  - `trim_line_cr` 与 `decode_cow`/`decode_bytes` 增加 canonical id 直接快路径（`"utf-8"` 最直接分支不调用归一化）并复用无分配解析分支（UTF-8/UTF-16 LE/BE/其他单字节换行编码分派，`encoding_rs_for` 保持同一编码实例），不改变任何裁剪/解码字节输出。
  - 默认不新增 `SourceFile` 字段；若 Phase 3 实测 1.3GB decode 仍 >1230ms（未达 ≥2×），再按 design.md 第 6 节采用最小私有 `SourceFile.encoding_kind` 并同步全部构造/重编码路径（不改变公开字段/API/协议）。
- 增加 ATDD 验收测试：全量别名/canonical/空白/大小写/非 ASCII/未知/超长输入等价对拍；`trim_line_cr`、`decode_cow`/`decode_bytes`/`line_content_bytes` 与 `SourceFile::line_content_bytes`/`decode_cow`/`decode_line` 在全部 11 种支持编码与边界字节上的逐字节等价；独立 integration test binary `crates/loglayer-core/tests/encoding_allocations.rs` 用计数 `GlobalAlloc` 确定性断言 ASCII 热路径零分配/零回退（单测试串行，不污染 lib 并行测试，不依赖 timing）；既有 stats/搜索/时间过滤/渲染/工作区搜索测试保持全绿。
- 用临时基准程序在 1.3GB `/tmp/opencode/large_test.log` 与小 fixture（UTF-8/GBK/UTF-16 LE/BE）复测并把基线/结果记录到 `docs/BENCHMARKS.md`；不写脆弱绝对耗时单测。

## Capabilities

### New Capabilities

- `encoding-normalization-hotpath`: 编码归一化、别名表、`trim_line_cr`、`decode_cow`/`decode_bytes`/`line_content_bytes` 的等价性、无分配热路径、性能门槛与不回退约束。

### Modified Capabilities

无（既有 `file-encoding-support` 的编码 id/别名/解码/检测语义、公开 API、协议与前端行为保持不变）。

## Impact

- 核心：`crates/loglayer-core/src/encoding.rs`（主要）；视基准结果可能微调 `crates/loglayer-core/src/source.rs` 的逐行 decode/trim 私有分派（不改变 `SourceFile` 公开字段/API/构造路径语义）。
- 测试：`crates/loglayer-core/src/encoding.rs` 的 `#[cfg(test)]` 等价/边界单测 + 独立 integration test binary `crates/loglayer-core/tests/encoding_allocations.rs`（计数 `GlobalAlloc`，单测试串行）；必要时仅在触发 Q2 门槛时于 `source.rs` 增加构造路径不变量测试；不修改既有测试预期。
- 文档：`docs/BENCHMARKS.md` 追加本轮基线/结果（保留既有内容）。
- 无协议生成类型、前端、依赖（零新增依赖）、版本号变化；默认只改 `encoding.rs`（仅在 Q2 条件触发时最小改 `source.rs`），不修改第 1–4 轮既有未提交改动，不触碰 `host.rs`/`state.rs`/`access.rs`/`rpc.rs`/其它 OpenSpec 变更。
