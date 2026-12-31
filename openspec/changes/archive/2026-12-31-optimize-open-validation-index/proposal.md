## Why

打开本地日志文件时，同一份文件在建立 mmap 后被完整扫描两次：先由 `text_validation::validate_log_file[_with_progress]` 做严格多编码校验（分类 valid/invalid_text/encoding_mismatch/binary 并产出 `TextInspection`），随后 `SourceFile::open` 再调用 `LineIndex::build` 用 `memchr` 全量扫描换行构建稀疏检查点。1.3GB / 22,919,353 行（ASCII CRLF）真实基线：`validate_log_file` 约 253–291ms，`SourceFile::open`（含 64KiB 编码采样、`LineIndex::build` 与内容采样指纹）约 167–193ms，合计约 427–452ms（宿主 `open_file` 实测约 445–472ms），其中约 40% 位于对已校验字节的第二次全文件扫描。

常见合法 UTF-8/ASCII 日志可以在**同一趟**扫描中完成严格校验与稀疏行目录构建，同时不改变任何打开语义、错误分类、检查字段、进度、取消与清理行为。非 ASCII/非法/二进制/多字节编码等必须与现有实现逐字段一致，必要时回退旧路径即可。

## What Changes

- 核心新增只服务打开路径的单趟入口 `SourceFile::open_validated(path, source_path, compressed, requested_encoding, generation, progress, cancel) -> Result<ValidatedSource, CoreError>`（`ValidatedSource { inspection, source }`），复用同一份只读 mmap、既有严格 UTF-8/ASCII 扫描器（含 SSE2 快路径）与同一套 `TextInspection` 决策逻辑。`path` 参数按旧 `SourceFile::open` 语义原样记录为 `SourceFile.path`（例如 gzip 派生路径/相对路径/符号链接），而实际 `fs::canonicalize(path)` 后的路径用于打开/mmap 与 `TextInspection.snapshot.path`，与 `inspect_internal` 的 canonical 打开路径一致；`source_path` 原样记录。
- 在已验证的 UTF-8 字节流上通过可选观察者同步喂给共享 `LineIndex` 构建状态机，得到与 `LineIndex::build` 逐字段（`checkpoints`/`line_count`/`bom_len`/`line_break`/`size`/`next_checkpoint`）相同的稀疏行目录；`SourceFile` 其余字段与旧 `SourceFile::open` + `Session` 的 `encoding_source` 覆盖结果逐项一致。
- 提取共享 `LineIndexBuilder` 状态机供 `LineIndex::build` 与单趟观察者共用，统一处理 BOM、空/仅 BOM、无尾换行、超长行、跨 1MiB 检查点阈值与 EOF 换行语义；`LineIndex::extend` 的既有优化前缀语义与测试保持不变。
- 单趟路径以与 `inspect_internal` 相同的 `canonical_requested`/`detect_encoding`/64KiB 样本规则确定主编码，仅当主编码解析为 `utf-8` 且快速检查 `status == "valid"` 且编码仍为 `utf-8` 时返回单趟索引；非 UTF-8 主编码直接走既有 `validate_log_file[_with_progress] + SourceFile::open`（不额外预扫）；UTF-8 主编码但快速检查失败时复用已完成的主扫描 `ScanOutcome` 作为 quick 结果（不重复 quick 扫描），再按既有逻辑处理候选编码/完整检查（必要时回退旧 `SourceFile::open`，例如自动检测到合法替代编码时）。错误分类、候选编码、`snapshot` 哈希、`samples`、`preview`/`preview_truncated`、`reason`、`policy` 等全部由既有代码产出并逐字段一致。
- 错误流与清理逐项保持：新入口内部按 `ValidationError::{Io,Cancelled,UnsupportedEncoding}` → `CoreError::{Io,Cancelled,InvalidEncoding}`、非 `valid` inspection → `CoreError::InvalidLog(Box<TextInspection>)` 映射；`Session::open_with_progress` 与 `SetFileEncoding` 的 `cleanup_read_path`/`cleanup_failed_open`/`map_core_error`/`invalid_log_rpc_error`/`settle_aborted_encoding_job` 对应关系、RPC `code`/`message`/`context.inspection` 与 gzip/空 `.loglayer` 清理副作用与旧路径一致。新入口 `cancel` 参数在核心测试中可验证取消不返回部分 `SourceFile`/索引且不写盘；宿主当前调用传 `None`，保持既有取消时机。
- 进度回调与旧 `validate_log_file_with_progress` **逐项序列相等**（不仅是单调/终点）：空文件、仅 BOM、1MiB 块边界与尾块、非 ASCII UTF-8 慢路径、快速失败进入完整检查、非 UTF-8 直接回退均保持相同映射与回调次数/重复值；`Session::open_with_progress` 在 `validate` 返回后补 `callback(100)`（旧流程合法 85/非法 95 均在 validate 内报告）。
- 仅将需要“校验后立即建立索引”的两处调用点接入单趟入口：`state.rs::Session::open_with_progress`（覆盖 `host.rs` RPC `OpenFile` 与 `Ready` CLI 路径）与 `host.rs` 的 `RpcCommand::SetFileEncoding` 后台任务。只读检查 `inspect_log_file`/`inspect_text_file` 与转换流程保持只读且**不**建立索引（以 `#[cfg(test)]` 计数/路径断言验证）；watch 全量重开/增量追加、`cutoff_view`、`from_memory`/`from_provider`、`reindex_with_encoding`、`LineIndex::build`/`extend`、CLI 预检保持既有路径与语义。
- 增加核心/宿主对拍单测与可复现基准记录（追加 `docs/BENCHMARKS.md` 新章节，不提交大文件或临时程序）；不写脆弱绝对耗时单测；不新增协议字段/命令/事件、不修改前端、不新增依赖、不升版本号、不发布、不归档；最小局部 diff，不覆盖/格式化第 1/2 轮未提交改动，不触碰 `access.rs`/`rpc.rs`、其它既有 OpenSpec 变更，不 commit。

## Capabilities

### New Capabilities

- `open-validation-index`: 定义打开路径“校验+稀疏索引”单趟执行的路径/字段等价、错误/进度/取消/清理语义、调用点边界与性能回归口径。

### Modified Capabilities

无。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`（共享 `LineIndexBuilder`、单趟入口、`SourceFile` 构造路径语义）、`crates/loglayer-core/src/text_validation.rs`（复用严格校验/ASCII 快路径与 inspection 决策、观察者、单趟入口、`inspect_*` 保持只读无索引）。
- 本地宿主：`crates/loglayer-local/src/state.rs`（约 1740–1770 行 `Session::open_with_progress` 校验+打开段接入单趟入口，保留 cleanup/进度/其余逻辑）、`crates/loglayer-local/src/host.rs`（约 1157–1176 行 `SetFileEncoding` 校验+打开段接入单趟入口，保留 plan/回滚/错误映射）。
- 明确不变：`main.rs` CLI 预检 `validate_log_file`、`host.rs` `InspectTextFile`、转换模块、`watch.rs` 全量/增量刷新与编码重建、`SourceFile::{open,from_memory,from_provider,cutoff_view,open_incremental,reindex_with_encoding}`、`LineIndex::{build,extend}`、`inspect_log_file`/`inspect_text_file` 只读语义。
- 协议/生成类型/前端/依赖无变化；测试新增对拍单测与基准记录；不新增持久化文件或缓存格式。
