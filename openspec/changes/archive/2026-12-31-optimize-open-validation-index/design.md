## Context

当前打开本地日志的精确调用链（以现有代码为准）：

1. `state.rs::Session::open_with_progress`（约 1691–1800 行）：
   - `raw_path = PathBuf::from(file_path)`；若 `raw_path.exists()` 则 `resolved = raw_path`（**保留相对路径**），否则拼 `current_dir`；`source_path = resolved.clone()`；`compressed = is_gzip_path(&source_path)`；`read_path = materialize_gzip(...)`（`.gz`）或 `resolved.clone()`（普通文件）。`source_path`/`read_path` 均不是 canonical。
   - 约 1740–1752 行调用 `text_validation::validate_log_file_with_progress(&read_path, requested_encoding, Some(callback))`（无 progress 时 `validate_log_file(&read_path, requested_encoding)`）；按 `ValidationError::{Io,Cancelled,UnsupportedEncoding}` 映射为 `CoreError::{Io,Cancelled,InvalidEncoding}` 并先执行 `cleanup_read_path(&read_path)`；`status != "valid"` 时先清理再返回 `CoreError::InvalidLog(Box::new(inspection))`。
   - 约 1767 行 `SourceFile::open(&read_path, &source_path, compressed, Some(inspection.encoding.as_str()), generation)`；失败同样清理；成功后用 `inspection.encoding_source` 覆盖 `source.encoding_source`；随后 `callback(100)`。
   - `cleanup_read_path`：仅 `compressed` 时删除派生文件、其父 `decompressed` 目录，且若打开前 `.loglayer` 不存在则仅在父目录名为 `.loglayer` 时删除空根目录。
2. `host.rs::RpcCommand::SetFileEncoding`（约 1110–1217 行）：锁内递增 `job_seq`、安装/取消 `active_cancel`、取走旧 `watch_cancel`，克隆 `source`/`layers`/`search`/`generation`；规则把 `""`/`"auto"` 归一化为 `requested = None`。`spawn_blocking` 内约 1157 行 `validate_log_file(&source.path, requested.as_deref())` 用 `validation_error_to_core` 映射，1157–1163 检查 `status != "valid"` 返回 `InvalidLog`，1165 行 `SourceFile::open(&source.path, &source.source_path, source.compressed, Some(inspection.encoding.as_str()), new_generation)`，1172 行覆盖 `encoding_source`，然后 `compute_plan_with_summaries_and_progress(..., &cancel_for_job, ...)`、`detect_json_lines`；任何错误走 `settle_aborted_encoding_job` + `map_core_error`。
3. `inspect_internal`（`text_validation.rs` 约 1530–1775 行）：先 `fs::canonicalize(path)?` 得到 `resolved`，`File::open(&resolved)` + mmap，64KiB 样本；`compute_hash` 时 `snapshot.path = resolved`（canonical）；请求编码按 `None|""|"auto" => None`、其它 `normalize_encoding`（失败 `UnsupportedEncoding(原字符串)`），主编码/来源按 `detect_encoding(sample)` 或显式 `"user"` 决定。`validate_log_file_with_progress`（约 1819–1856）先做 `compute_hash=false` 的 quick 检查；quick `status == "valid"` 时 `callback(85)` 直接返回，否则用 `compute_hash=true` 完整检查（full progress 85..95）后 `callback(95)`。`validate_log_file` 无 progress 时同逻辑。`inspect_log_file` 固定 `compute_hash=true` 且接受 cancel、不接受 progress。
4. `SourceFile::open`（`source.rs` 约 578–617 行）：用调用方 `path`（不 canonicalize）打开并 mmap，`SourceFile.path = path`、`source_path = source_path`；`size = metadata.len()`，`sample` 前 64KiB；`resolve_encoding(requested_encoding, sample)` 得到编码/来源（传入 `Some(inspection.encoding)` 时必为规范化 id + `source="user"`）；`LineIndex::build(data, encoding)` 全文件扫描换行；`content_fingerprint(data)`；`latest_timestamp: OnceLock::new()`、`cutoff_bytes: None`。
5. `host.rs::cleanup_failed_open`（3548 行）依赖 `session.compressed` 与 `session.source.path` 的路径组件包含 `"decompressed"` 后删除文件；`Session::open_with_progress` 的 `cleanup_read_path` 依赖局部 `read_path`；`host.rs` `OpenFile`（约 1009 行）调用 `Session::open_with_progress`；`Ready`（约 1686 行）调用 `Session::open`；`main.rs` CLI 启动预检（约 406 行）仅 `validate_log_file`；`InspectTextFile`（约 2493 行）调用 `inspect_log_file`；`watch.rs` 约 198/246 行调用 `SourceFile::open`/`open_incremental`；`reindex_with_encoding` 仅 `LineIndex::build`。

约束：只做性能优化，保持打开语义/错误/字段/进度/取消/清理/工作区副作用；ATDD；Phase 1 不改生产/测试代码；不覆盖第 1/2 轮未提交改动、`access.rs`、`rpc.rs`、其它 OpenSpec 变更；不升版本、不发布、不 commit、不归档。

## Goals / Non-Goals

**Goals:**

- 对常见合法 UTF-8（含 ASCII）日志，在同一趟只读 mmap 扫描中完成严格校验与稀疏 `LineIndex` 构建，并复用同一份映射构造 `SourceFile`，消除打开路径的第二次全文件扫描。
- 单趟结果与旧 `validate_log_file[_with_progress] + SourceFile::open` 在全部字段、检查点、错误变体、RPC 错误载荷、进度序列、取消与清理副作用上逐项一致。
- 复用现有 SSE2 ASCII 快路径、严格 UTF-8 扫描与 `TextInspection` 决策代码，不复制语义；`inspect_*`/转换/旧调用方零索引开销、零额外分支开销。
- 记录可复现基线与性能回归口径；不写脆弱绝对耗时单测。

**Non-Goals:**

- 不优化 `inspect_log_file` 的全文件 SHA-256 快照成本（1.3GB 约 4s），不改变只读检查语义/返回值。
- 不改变 `validate_log_file[_with_progress]`、`inspect_log_file`、`SourceFile::open`、`LineIndex::build/extend` 的既有公开行为。
- 不向 watch、`open_incremental`、`cutoff_view`、`from_memory`/`from_provider`、`reindex_with_encoding` 引入校验；不优化 gzip 解压本身。
- 不改协议/RPC/前端/持久化；不新增依赖/缓存格式；不优化其它扫描路径。

## Decisions

### 1. 新核心入口、路径语义与字段等价（Q1）

新入口建议放在 `source.rs`：

```rust
pub struct ValidatedSource {
    pub inspection: TextInspection,
    pub source: SourceFile,
}
impl SourceFile {
    pub fn open_validated(
        path: &Path,                    // 旧 SourceFile::open 的 path（read_path 原样）
        source_path: &Path,             // 旧 source_path 原样
        compressed: bool,
        requested_encoding: Option<&str>,
        generation: u64,
        progress: Option<&dyn Fn(u32)>,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<ValidatedSource, CoreError>;
}
```

- **路径双重语义（必须分别保留）**：入口内部先按 `inspect_internal` 执行 `resolved = fs::canonicalize(path)?`；用 `File::open(&resolved)` + metadata + mmap 作为校验与索引的同一份只读数据；`TextInspection.snapshot.path`（仅完整检查有）仍取 `resolved` canonical。构造 `SourceFile` 时 `path` 字段写**调用方传入的 `path` 原值**（即旧 `read_path`：gzip 派生路径、相对路径、符号链接或带 `..` 的非 canonical 路径），`source_path` 字段写传入 `source_path` 原值；`compressed`、`generation` 原样。绝不能把 `SourceFile.path` 改成 canonical，否则 `host::cleanup_failed_open` 对 `.loglayer/decompressed` 组件的判断、`Session.source_path` 相对性、导出/书签/锚点/`converted_from` 路径显示、watch 重新打开路径与 `SetFileEncoding` 的 `source.path` 都会偏离旧行为。
- **`SourceFile` 字段逐项构造**：`size = metadata.len()`（与旧 `open` 同一句柄；`Backing` 为 `Mmap(Arc<Mmap>)` 或空文件 `Empty`，`data()` 按 `size.min(mmap.len())`）；`encoding` = `inspection.encoding`（已规范化 id）；`encoding_label` = `encoding::spec(&inspection.encoding).label`；`encoding_source` = `inspection.encoding_source.clone().unwrap_or_else(|| "user".into())`（精确复现旧流程先 `resolve_encoding(Some(encoding))` 得 `"user"`、再 `if let Some(v)=inspection.encoding_source { source.encoding_source = v }` 的结果；当前 valid inspection 均有 `Some`，但保留 None 回退语义）；`index` 为观察者 builder 的 `LineIndex`（成功单趟）或旧 `LineIndex::build`（回退）；`content_fingerprint` 用同一 `content_fingerprint(data)`；`latest_timestamp = OnceLock::new()`；`cutoff_bytes = None`；`path/source_path/compressed/generation` 如上。
- **编码解析矩阵**（必须与 `inspect_internal` + 旧 `SourceFile::open` 完全一致）：
  - `canonical_requested`：`None | Some("") | Some("auto") => None`；`Some(value) => normalize_encoding(value)`，失败返回 `ValidationError::UnsupportedEncoding(原 value 字符串)` → `CoreError::InvalidEncoding(原字符串)`（不是 `resolve_encoding` 的 `"Unsupported encoding: ..."` 格式，因为旧 `Session` 先在 validate 阶段拦截）。
  - `requested_label = canonical_requested.unwrap_or("auto")`。
  - auto：`detected = detect_encoding(sample[..min(64KiB)])`；`primary = detected.encoding`；`primary_source = detected.source`（如 `"utf-8"`/`"bom"`/`"fallback"`/`"detected"`/`"utf-16"`）；显式：`primary = canonical`，`primary_source = "user"`，不调用检测。
  - 扫描后若合法：旧流程 `SourceFile::open(..., Some(inspection.encoding))` 会再次 `resolve_encoding` 得到同样的 id 和 `"user"`；`Session`/`SetFileEncoding` 随后用 `inspection.encoding_source` 覆盖。新入口直接使用校验得到的 id + inspection source，结果一致（含 auto 空文件 `"fallback"`、UTF-8 BOM `"bom"`、显式指定带 BOM 文件 `"user"`、自动检测到合法替代编码如非法 UTF-8 样本检测为 `windows-1252` 时 `status="valid"`, `encoding_source="detected"`, `reason="alternate_encoding_valid"`）。
  - 非 UTF-8 主编码（GBK/UTF-16 LE/BE/Windows-1252/Shift_JIS/Big5 等）及显式编码不匹配：整段走既有 `validate_log_file[_with_progress]` + `SourceFile::open`，字段由旧代码生成；singletrip 的 `SourceFile` 不会用于这些编码。
- **测试矩阵（Q1）**：核心与宿主测试须覆盖 `path`/`source_path`：
  - 普通绝对路径；相对路径（在当前目录可构造如 `./name.log` 或 `sub/../name.log`，核对 `SourceFile.path` 原样保留而 `inspection.snapshot.path` 为 canonical）；
  - Unix 符号链接文件（`SourceFile.path`/`source_path` 保持链接路径，snapshot.path 为链接目标 canonical，数据/指纹/行目录一致；若平台不支持则 `#[cfg(unix)]`）；
  - gzip 派生路径（经 `materialize_gzip` 或 `Session` 打开 `.gz`，核对 `source.path` 位于 `.loglayer/decompressed/...` 且 `compressed=true`、`source_path` 指向 `.gz`；已有 `valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache` 等回归）；
  - 编码矩阵：auto 空文件/ASCII/UTF-8 CJK/BOM UTF-8/UTF-16 LE/BE BOM/GBK/Win-1252/非法 UTF8 auto 替代 valid；显式 `utf-8`、别名 `UTF8`/`utf_8`/`cp936`/`utf16`、空字符串/`"auto"`、不匹配（GBK 文件显式 utf-8）与不支持编码；逐项比较 `TextInspection` 与 `SourceFile` 全部公开/内部字段（含 `encoding`/`encoding_source`/`encoding_label`/`requested_encoding`/`line_count`/`content_fingerprint`/`data`/`sample`/`generation`/`compressed`/`path`/`source_path`/`cutoff_bytes`）。
- **调用点**：`state.rs::Session::open_with_progress` 把原 validate 匹配 + `SourceFile::open` + coverage 段替换为 `SourceFile::open_validated(&read_path, &source_path, compressed, requested_encoding, generation, progress, None)`，错误统一先 `cleanup_read_path(&read_path)` 后按原 `CoreError` 返回；成功 `inspection` 已由入口用于构造 source，无需再次覆盖；`callback(100)` 位置不变；其余流程不变。`host.rs::SetFileEncoding` 在 `spawn_blocking` 内把 validate + SourceFile::open + override 段替换为 `SourceFile::open_validated(&source.path, &source.source_path, source.compressed, requested.as_deref(), new_generation, None, None)`，失败仍走 `settle_aborted_encoding_job` + `map_core_error`，成功继续 `compute_plan_with_summaries_and_progress(..., &cancel_for_job, ...)` 与 `detect_json_lines`。新入口内部 fallback 使用旧 `SourceFile::open` 时也必须传入相同 `path/source_path/compressed/generation`。

### 2. 错误映射与取消/清理（Q2）

新入口返回 `Result<ValidatedSource, CoreError>`，内部错误转换必须逐项固定：

| 发生位置/旧错误 | 新入口返回 | Session/SetFileEncoding 旧映射 | RPC/清理行为 |
| --- | --- | --- | --- |
| `fs::canonicalize`/`File::open`/metadata/mmap IO 失败（旧 `ValidationError::Io` 或 `CoreError::Io`） | `CoreError::Io(err)`（原值保留） | Session `cleanup_read_path` 后 `CoreError::Io(err)`；SetEncoding `settle_aborted_encoding_job` 后 `map_core_error` | `map_core_error`：NotFound（消息含 no such file/not found/os error 2）、InvalidInput（invalid gzip/corrupt/unexpected end）或 Internal；`cleanup_read_path` / `cleanup_failed_open` 副作用一致 |
| 显式不支持编码（旧 `ValidationError::UnsupportedEncoding(raw)`） | `CoreError::InvalidEncoding(raw)`（raw 为原值字符串） | Session `cleanup_read_path` 后 `InvalidEncoding`；SetEncoding `validation_error_to_core` 同 | `map_core_error` → `InvalidInput`，message=raw；无派生文件残留 |
| 取消（旧 `ValidationError::Cancelled`） | `CoreError::Cancelled` | Session `cleanup_read_path` 后 `Cancelled`；SetEncoding 映射同 | `map_core_error` → `RpcErrorCode::Cancelled`, `"cancelled"`；不产生会话/索引；清理一致 |
| inspection.status != `"valid"`（invalid_text/binary/encoding_mismatch） | `CoreError::InvalidLog(Box::new(inspection))`（inspection 原样） | Session 清理后返回；SetEncoding 同 | `map_core_error` → `invalid_log_rpc_error`：`encoding_mismatch`→`EncodingMismatch`/`"encoding mismatch"`/`context code="encoding_mismatch"`；`binary`→`BinaryFile`/`"binary file"`/`"binary_file"`；其余→`InvalidTextFile`/`"invalid text file"`/`"invalid_text_file"`；均带 `status` 与 `inspection: DTO`；`context.fileId` 由调用方附加 |
| 回退旧 `SourceFile::open` 失败 | 原样返回 `CoreError::Io/InvalidEncoding` | 同上 | 与旧路径相同；不返回部分 `ValidatedSource` |
| 成功 | `Ok(ValidatedSource)`，只有 `status=="valid"` | 无 cleanup；继续后续流程 | 无新增写副作用 |

- 错误顺序与旧代码一致：先 `canonicalize`（在 Session 已经 `!resolved.is_file()` 预检并返回 `CoreError::InvalidData("file not found: ...")` 之后，因此 `OpenFile` 缺失路径仍走既有 `InvalidInput`/`file not found` 分支不变；直接 core 入口/`SetFileEncoding` 才进入 canonicalize IO），再规范化请求编码，再打开文件/mmap。核对 `inspect_internal` 实际顺序为 `canonicalize` → `canonical_requested` 归一化（不支持编码在此返回 `UnsupportedEncoding(原值)`）→ `File::open(&resolved)` → metadata/mmap → 检测扫描；必须逐步照搬：不支持编码时尚未打开文件/mmap，IO 打开失败在不支持编码检查之后发生。测试锁定该优先级与 Session 预检分支。
- 取消：新入口保留 `cancel: Option<&dyn Fn() -> bool>`。`inspect_log_file` 的 cancel 语义不变（`ValidationError::Cancelled`，不返回 inspection/索引、不写盘）。新入口在开始及既有 `StreamScanner::feed`/`finish`/`maybe_cancel` 检查点检查 cancel，取消时立即返回 `CoreError::Cancelled`，不构造/不返回 `ValidatedSource` 或部分 `LineIndex`。**宿主两处调用均传 `None`**：`Session::open_with_progress` 原本不向 validate 传 `cancel`（由宿主 pending-open 取消 + 返回后 `cleanup_failed_open` 处理），`SetFileEncoding` 原本只把令牌用于 `compute_plan`/提交栅栏；传 `None` 保持既有取消时机。核心单测额外直接测试预取消与中途取消（确定性回调计数，不 sleep）返回 `Cancelled` 且无源/索引/文件写入。
- 单测要求：
  - 核心：`open_validated` 对合法/非法 UTF-8/NUL/二进制签名/编码不匹配/不支持编码/缺失路径/预取消+中途取消返回上述精确变体与字段；旧 `validate_log_file` + `SourceFile::open` 作为对照断言 `Debug`/`match` 变体、消息与 inspection 字段完全一致；`inspect_log_file` 取消仍返回 `ValidationError::Cancelled`。
  - 宿主：复用/扩展现有 `open_file_emits_indexing_progress_and_failure_error`、`invalid_log_open_conversion_and_derived_traceability`（InvalidTextFile + inspection）、`encoding_switch_rejects_invalid_target_and_preserves_session`（EncodingMismatch + inspection + session 不变）、`valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache`、`corrupt_gzip_open_fails_without_residual_resources`、`open_failure_leaves_state_and_revision_unchanged`；补充二进制 `BinaryFile`、`OpenFile` 不支持编码（InvalidInput + raw message）、`OpenFile` 取消（Cancelled + 会话/解压缓存清理）、`OpenFile` 非法 gzip/校验失败后 `.loglayer/decompressed` 与空 `.loglayer` 回滚、`SetFileEncoding` 取消/失败 `settle_aborted_encoding_job` 清理且旧会话与 `job_seq` 不变；断言 RPC `code`/`message`/`context["fileId"]`/`context["code"]`/`context["status"]`/`inspection` DTO 与旧路径等价（可对照旧实现夹具或固定期望值）。

### 3. 进度回调精确等价（Q3）

旧实现事实（`validate_log_file_with_progress` 1819–1856 + `scan_bytes_encoding` 1391–1406）：

- `quick_progress(p) = p*85/100`（整数截断），`full_progress(p) = 85 + p*10/100`。
- `scan_bytes_encoding(data, ..., progress)`：开始先 `callback(0)`；每个 1MiB 块后 `pct = min(100, floor(offset*100/data.len()))`（空串 `data.len()==0` 时无循环，仅一次 0）；喂给传入的映射函数。空文件的 quick 序列为 `[0]` 后 `validate` 显式 `85`；仅 BOM（3 字节）一块 `pct=100→85`，随后再显式 `85`，原始回调为 `[0,85,85]`（`ProgressEmitter` 去重/节流后为 `[85]`）。
- 合法 quick：`quick_progress` 的全部回调（`0, chunk... ,85`）后调用 `callback(85)`（显式），随后 `Session` 在源构造成功后调用 `callback(100)`；不再执行 full 检查。非 ASCII 合法 UTF-8 也走同一 `scan_bytes_encoding` 回调序列（`emit_text` 不另调减少/跳过）。
- quick 非 `"valid"`：先按 `quick_progress` 走完 quick（0..85，含末尾 `85`），然后 `full_progress` 完整检查：`callback(0)→85`，每块 `85+floor(pct*10/100)`（到 95），循环结束 `callback(95)`；随后 `validate` 显式 `callback(95)`。因此 raw 序列中会出现相邻/重复的 85、95；`Session` 在成功打开后补 100（但 non-valid 不会继续打开）。
- 非 UTF-8 主编码：旧路径同样由 `validate_log_file_with_progress` 产生 quick/full 回调；新入口必须在发出任何新回调之前直接委托旧函数或复刻完全相同的 quick/full 调用顺序。
- 取消：`validate_log_file_with_progress` 无 cancel 参数；`inspect_log_file` 有 cancel 无 progress。新入口同时支持 progress+cancel 是新增内部组合，规定取消后不再调用回调、无结果/索引；对宿主两处现有路径 cancel=None，因此与旧回调序列的逐项比较不受影响。

新入口必须**逐项保持 raw 回调序列与调用次数**（不是仅单调/终点）：

1. 使用与旧实现相同的 1MiB 外层分块与 `scan_bytes_encoding` 进度计算；观察者不得改变 `StreamScanner` 的块切分/pending 合并或回调发生点。`progress` 传入时按同公式映射，空/仅 BOM/跨块/尾块/非 ASCII 慢路径全部同序列。
2. 合法 UTF-8（含 ASCII）单趟：走 `quick_progress` 扫描；quick `status=="valid"` 且编码为 utf-8 后显式 `callback(85)` 返回；Session 补 100。序列与旧路径逐项相同。
3. UTF-8 主编码 quick 失败/替代编码：复用本次扫描的 `ScanOutcome` 与 post-scan 决策得到与旧 quick 完全相同的 `TextInspection`（包括替代编码 valid 如自动检测 Win-1252 的样本）。若 quick `status != "valid"`，调用既有完整检查（`compute_hash=true`）并传入 `full_progress`（与旧代码相同的完整扫描/候选扫描路径，候选扫描原本不传 progress），再显式 `callback(95)`；由于 quick 已复用，不会重复一次 quick 扫描/回调。若 quick `status == "valid"` 但编码是替代编码，按旧逻辑显式 `callback(85)` 返回且不执行 full；索引不可用，用旧 `SourceFile::open` 构造替代编码源。
4. 非 UTF-8 主编码：在发出任何回调前直接委托旧 `validate_log_file_with_progress`（或内部完全等价流程），再走旧/共享源构造；旧序列完全不变。
5. 确定性测试（不依赖耗时）：对同一 fixture 分别捕获旧 `validate_log_file_with_progress` 与新的等价入口（以及完整 Session 回调包装：新入口约定与 validate 序列相同，Session 成功后追加 `100`）的 `Vec<u32>`，逐项 `assert_eq!` 并断言调用次数与重复值一致。fixtures 至少包含：空文件、仅 UTF-8 BOM、<1MiB、恰好 1MiB、1MiB±1、多块且尾块不足 1MiB、ASCII CRLF、非 ASCII UTF-8 慢路径（含跨 1MiB 边界多字节字符）、非法 UTF-8（显式 utf-8 与 auto 检测替代 Win-1252 两类）、二进制/编码不匹配 quick→full、GBK/UTF-16/Windows-1252 非 UTF-8、不支持编码（无扫描回调/错误）。测试同时断言每个序列非递减且 ≤100；取消场景单独断言取消后无更多回调、无结果。

### 4. 共享 `LineIndexBuilder` 与观察者正确性（Q4）

**共享 builder**：提取 `LineIndexBuilder`（初始化、`on_newline`、`finish`），`LineIndex::build` 改为驱动它；规则逐字保持当前实现：

- `bom_len = encoding::bom_length(data, encoding)`；若 `bom_len as u64 >= size`（空/仅 BOM/大小≤BOM）立即返回空 `checkpoints`、`line_count=0`、`bom_len`、`line_break=sp.line_break`、`size`、`next_checkpoint = bom_len as u64 + BLOCK_BYTES`。
- 否则初始 `checkpoints = [{offset: bom_len as u64, line: 0}]`，`next_cp = bom_len as u64 + BLOCK_BYTES`，`line_count=0`。
- 每个换行 break 位置 `break_pos`：`next = break_pos + line_break.len()`；`line_count += 1`；若 `next >= size`（换行在 EOF）则结束、不建检查点；否则若 `next as u64 >= next_cp`（严格 `>=`）压入 `{offset: next, line: line_count}` 并 `while next as u64 >= next_cp { next_cp += BLOCK_BYTES }`（一次换行即使跨多个块也只压一个检查点，追平所有已越过阈值）。
- 收尾：若非 EOF 换行结束且 `pos < data.len()`（等价：`size > bom_len` 且末尾字节不是换行）`line_count += 1`；`next_checkpoint` 为追平后的 `next_cp`（空/仅 BOM 分支为 `bom_len + BLOCK_BYTES`）。
- UTF-8 单字节换行 `b"\n"`；UTF-16 双字节换行的 `find_break` 2 字节对齐与 `extend` 前缀语义不动。`LineIndex::extend` 保持既有实现/行为不改（不强行改用 builder）；保留并运行 `source.rs` 现有 `LineIndex::build`/`extend` 单测（随机/边界扩展对拍）。

**SSE2 观察者多换行公式（必须写进实现/测试）**：ASCII 快路径 16B 向量已经计算 `nl_mask = movemask(cmpeq(v, '\n'))`。设向量起点绝对偏移 `abs`，向量前累计行数为 `base_line`（即处理该向量前的 `line_count`，含此前所有 `\n` 及非换行尾行只在最终收尾加，过程中只累计换行数）。处理顺序：

1. 先令 `line_count += popcount(nl_mask)`（所有换行都计入行数）。
2. 仅当 `nl_mask != 0` 且 `(abs + 16) as u64 >= *next_cp` 才需要检查阈值（否则该向量内任何 `next <= abs+16 < next_cp`，不会建点；`next_cp` 为下一次可能建点的最小行首偏移）。
3. 按 `bits = nl_mask` 从低字节到高字节枚举（`tz = bits.trailing_zeros()`，`bits &= bits - 1`）：`break_pos = abs + tz`；`next = break_pos + 1`；该换行后的行号必须是 **`base_line + (nl_mask & ((1u32 << tz) - 1)).count_ones() as u64 + 1`**（即“向量前累计行数 + 该换行在 nl_mask 中的序号（1-based）”），**不是**当前的 `line_count`（当前可能已包含后续换行）。若 `next >= len`（EOF 换行）跳过；否则若 `next as u64 >= *next_cp` 压入 `{offset: next, line: 行号}` 并 `while next as u64 >= *next_cp { *next_cp += BLOCK_BYTES }`。16B 向量最多跨一个 1MiB 阈值，但仍按所有置位循环并按 `while` 追平，保证与 `LineIndex::build` 相同。
4. 尾部不足 16B 的标量逐字节同理：遇 `\n` 先 `line_count +=1` 再按 `next` 判断/建点，行号即当前累计行数；遇到非 ASCII/NUL 返回 `None` 触发慢路径并最终丢弃/重扫（不会产出部分索引）。
5. 最终非换行结尾 `line_count += 1`（与 builder finish 一致）。

**慢路径（合法非 ASCII UTF-8）与块边界**：`StreamScanner` 外层仍 1MiB 分块，`feed_utf8_data` 用 `utf8_incomplete_tail_len` 把最多 1–3 字节跨块多字节前缀移入 `pending`，下一块与 pending 合并递归（`next_abs` 保持 pending 起始绝对偏移，`processor.offset_base` 为当前 data 首字节原文件绝对偏移）。观察者在 `emit_text` 已遍历字符的位置检测 `\n`（UTF-8 `\n` 恒为单字节 0x0A，不会出现在多字节序列内），用 `processor.offset_base + text 字节偏移` 得到原始文件绝对 break 偏移并喂 builder；BOM 由 `feed_utf8` 跳过且 `offset_base` 从 bom 后开始，builder 初始偏移同 `bom_len`。预览仍由既有 `ScanProcessor::push_preview` 按（Unicode 标量/ASCII 字节）4096 上限生成，不受观察者影响。测试必须覆盖：CJK 3 字节字符跨 1MiB 块边界且其前后有换行、多字节字符后紧接 `\n` 且 `\n` 落在块边界两侧、BOM+多字节、CRLF 多字节、预览截断（4096 字符可能 >4096 字节）以及全部 `LineIndex` 字段与 `LineIndex::build` 逐项相等。
**降级策略**：任务先实现/测非 ASCII UTF-8 观察者（语义与性能）；若其实现风险或收益不值得，允许降级为“仅 SSE2 ASCII 快路径单趟、非 ASCII UTF-8 回退旧双趟”，降级后仍满足 spec 的逐字段等价与性能目标（1.3GB ASCII），但必须在 tasks 中记录“测过慢路径并决策”、保留非 ASCII UTF-8 对拍测试（走回退路径结果一致），不得既声称覆盖非 ASCII 单趟却无测试/测量。设计倾向先实现完整 UTF-8 慢路径观察者，若实现复杂度过高再按上述门禁降级。

**观察者集成与零开销**：通过 `Noop`/`LineIndexSink` 泛型单态化进入 `scan_ascii_plain_fast`/`apply_ascii_plain`/`emit_text`（或等价零成本枚举），旧 `inspect_log_file`、转换 writer/hash 路径使用 `Noop` 被编译器消除分支；不在新入口外构造 builder/索引。`inspect_log_file` 不建索引的验证：在 `#[cfg(test)]` 观察者激活/`LineIndexBuilder` 构造处增加仅测试编译的计数器（线程局部或带串行 guard 的测试钩子避免并发测试串扰），断言 `inspect_log_file`/`inspect_text_file`/转换/`strings` 提取期间计数为 0，而新单趟打开合法 UTF-8 时计数 >0；同时由代码路径审查确认 `inspect_internal` 只走无 sink 路径，release 无计数开销。

### 5. 性能验收与回归口径（Q5）

- **1.3GB 验收协议**：固定 fixture `/tmp/opencode/large_test.log`（1.3GB ASCII CRLF，原生 ext4）；记录环境/commit/命令/页缓存状态（明确是否冷缓存或预热；默认先 1 次预热再测，冷缓存须另注明；每次测量记录原始值）；同轮交替/同机至少 1 次预热 + 3 次测量取中位数，分别测旧 `validate_log_file + SourceFile::open` 与新单趟打开（并在可行时记录宿主 `open_file` 墙钟）；目标同轮中位数相对旧路径下降 **≥25%**（旧基线 426.8–451.9ms；原型扫描 275.5ms，另一轮 285–302ms；估计新路径 282–302ms，目标保守 ≤320ms 或旧中位数×0.75 且 ≤单趟原型扫描+指纹+10% 噪声）；不得用绝对耗时作单测断言，性能只作为基准记录/手工复测门禁。
- **回退路径无二次 quick 扫描**：非 UTF-8 主编码直接走旧 validate+open，零额外快速扫描；UTF-8 主编码但非法时复用本次 `ScanOutcome` 作为 quick 结果，只执行旧逻辑本就有的完整（hash）检查，总完整扫描次数与旧路径相同（旧路径为 quick+full=2 次，新路径为带观察者 quick+full=2 次，绝不为 3 次）；若自动检测替代编码 valid，则只 quick=1 次 + 旧编码 `SourceFile::open` 1 次（与旧路径相同）。若复用 quick 导致字段/`snapshot` 任何差异，以逐字段等价为先（宁可回退旧 validate 重扫），不得为性能牺牲正确性。
- **回归 fixture 与门禁**：同轮旧/新中位数对比 256KB/4MB ASCII、8MB UTF-8 CJK、GBK、UTF-16 LE/BE、Windows-1252、非法 UTF-8（auto 检测替代 Win-1252 valid 与显式 `utf-8` 非法两类，后者必须验证无第三次扫描）、非法+NUL、二进制 8MB/小样本；小文件与回退路径中位数允许 ≤10% 噪声内（不显著退化），合法 ASCII 4MB/256KB 预期持平或略优；只读 `inspect_log_file` 行为与耗时同量级。基准临时程序/fixture 清理，不提交大文件。
- **既有回归**：抽取 `LineIndexBuilder` 后运行 `cargo test --workspace`，重点覆盖 `source.rs` 所有 `LineIndex::build`/`extend`/`open_incremental`/`cutoff_view` 单测、watch 刷新、内存源、编码切换与只读 inspect 测试；`SourceFile::open` 公开行为/签名不变。

### 6. 调用点边界与工作区安全（Q6）

| 调用点（以当前代码为准） | 处理 | 依据/影响 |
| --- | --- | --- |
| `state.rs::Session::open_with_progress`（约 1740–1777 行） | **改**：validate+error cleanup+`SourceFile::open`+`encoding_source` override 合并为 `open_validated` + 统一 `cleanup_read_path` 错误处理 | 覆盖 `host.rs::OpenFile`（约 1009 行）与 `Ready`（约 1686 行 `Session::open`）；保留 gzip `materialize_gzip`、`cleanup_read_path`、进度 100、书签/JSON 等 |
| `host.rs::RpcCommand::SetFileEncoding`（约 1110–1217 行，校验 1157、打开 1165） | **改**：`spawn_blocking` 内 validate+open+override 合并为 `open_validated`，之后 compute_plan/cancel/commit/error 处理不变 | 当前确实调用 `validate_log_file(&source.path)` 与 `SourceFile::open(&source.path, &source.source_path, source.compressed, ...)`；保留 `requested` 空/auto 归一化、`settle_aborted_encoding_job`、`map_core_error` |
| `host.rs::InspectTextFile`（约 2493 行）/`state`? /`conversion.rs`/`convert_log_file_snapshot`/strings | 不变 | 只读 `inspect_log_file`（`compute_hash=true`），不建索引、不写盘 |
| `main.rs` CLI 预检（约 406 行） | 不变 | 只读 `validate_log_file`，退出码/错误文案不变；实际打开在 `Ready` 走新入口 |
| `watch.rs::open_full`（约 198）/`open_full_verified`/`compute_refresh`/`open_incremental`（约 246） | 不变 | 保持原重写/追加/截断判定、`LineIndex::extend` 与无校验语义 |
| `SourceFile::{open,from_memory,from_provider,cutoff_view,open_incremental,reindex_with_encoding}`、`LineIndex::{build,extend}` | 不变（`build` 内部改用等价 builder，`extend` 逻辑不变） | 内存源、截断视图、重索引、公开 API 与既有测试行为不变 |
| `inspect_log_file`/`inspect_text_file` | 不变 | 只读检查，不建索引，取消/快照字段不变 |

`host.rs` 的 `cleanup_failed_open`（3548 行）继续依赖 `session.source.path` 原值与 `session.compressed`；`Session::open_with_progress` 局部 `cleanup_read_path` 继续使用 `read_path`。实现时对 `source.rs`/`state.rs`/`host.rs` 仅做最小局部 diff，不重排/格式化既有第 1/2 轮改动（`source.rs` 的 `ScanSource`/compressed 等、`host.rs` stats/watch 改动、`state.rs` 会话字段），不 commit、不升版本。

### 7. 替代方案对比

| 方案 | 描述 | 结论 |
| --- | --- | --- |
| **(a) 在 validation 扫描中同步构建 LineIndex/checkpoints** | 扩展现有校验扫描直接产出索引。 | 优点：天然单趟、复用扫描器。缺点：非 UTF-8/非法/二进制路径也需维护索引或丢弃，可能拖慢少见编码并扩大语义维护面。**部分采纳**：仅合法 UTF-8 主编码启用观察者，其余回退旧路径。 |
| **(b) 快速 ASCII 预判 + 单趟校验+索引、异常回退旧双趟** | 先判断纯 ASCII 再单趟，异常回退旧 `validate+open`。 | 优点：实现面小、1.3GB ASCII 收益大、回退完全复用旧代码。缺点：多字节 UTF-8 仍双趟；若预判不完整会额外扫前缀且进度/回退更复杂。**演进取舍**：直接按主编码为 UTF-8 在共享扫描器挂观察者（含 ASCII/合法多字节），避免预判前缀扫描；必要时可降级为仅 ASCII 单趟（见 Q4 降级门禁）。 |
| **(c) 让 `LineIndex::build` 同时做严格校验** | 把校验/分类/预览/错误塞进 `LineIndex`。 | 拒绝：`LineIndex` 被 watch、`extend`、`cutoff_view`、内存源、重索引、搜索/统计等大量调用，不应承担编码校验/策略/快照职责，否则这些路径要么承担非法扫描成本要么出现两套行为，破坏纯索引语义。 |
| **(d) 懒索引 / 打开后异步校验** | 先返回未校验/初步校验源，后台再校验建索引。 | 拒绝：改变打开语义与安全边界（未校验非法/二进制/编码不匹配先进入 UI/搜索/导出），进度/错误/取消/清理与 watch/导出指纹一致性全部打乱。 |
| **(e) 复用/缓存上次校验结果或持久化索引** | 跨打开缓存 inspection 或行目录。 | 拒绝：文件可能被同大小同 mtime 改写，需要新失效/持久化格式；超出范围且无既有契约。 |

## Risks / Trade-offs

- **[`SourceFile.path` 被写成 canonical 导致清理/导出/watch 偏移]** → 明确双路径参数：canonical 仅用于打开/mmap/snapshot.path，`SourceFile.path`/`source_path` 保留传入原值；测试相对/符号链接/gzip 派生路径与 cleanup。
- **[检查点 off-by-one / SSE2 多换行行号错误]** → 共享 `LineIndexBuilder`；SSE2 用 `base_line + 前序 nl_mask 位计数 + 1` 公式；覆盖阈值 ±1、同一向量多换行、阈值恰 EOF、EOF 换行/无换行、CRLF、长行、BOM；逐项比较所有 `LineIndex` 字段。
- **[慢路径块边界/偏移错误]** → 复用 `StreamScanner` 既有 pending/offset_base/BOM 逻辑，观察者仅消费已验证文本的 `\n` 原始偏移；测 CJK 跨 1MiB 边界、多字节后换行、BOM、预览按字符截断；必要时按 Q4 门禁降级为仅 ASCII 单趟。
- **[进度序列偏差]** → 复用旧 1MiB 分块/映射公式与 quick/full 阶段，快速失败复用 quick outcome；对同一 fixture 记录旧/新 `Vec<u32>` 逐项相等（含重复值/次数）；non-UTF8 委托前零回调。
- **[错误流/清理/RPC 载荷偏差]** → 新入口返回 `CoreError` 的固定映射表，宿主仅替换内部调用保留 `cleanup_read_path`/`settle_aborted_encoding_job`/`map_core_error`；核心/宿主逐错误变体与 RPC context/inspection 测试；gzip/空 `.loglayer` 回归。
- **[回退路径多扫或字段差异]** → 非 UTF8 直接旧路径；UTF8 快速失败复用 quick，总扫描次数不增加；字段/`snapshot` 优先正确性，出现差异回退旧完整流程；基准对比回退路径 ≤10% 噪声。
- **[只读 inspect 误建索引]** → 无 sink 路径 + `#[cfg(test)]` 激活计数线程局部测试钩子验证 inspect/转换/strings 计数 0；release 零开销。
- **[小文件/指纹成本与内存]** → 单趟仅省校验/索引重复扫描，指纹固定成本不变；新增内存仅为检查点 Vec（约 16B/1MiB，1.3GB ≈ 20KB），不增加全文件堆缓冲；小文件不显著退化（≤10% 中位数噪声），不写绝对耗时单测。
- **[抽取 builder 破坏 extend/既有源语义]** → `extend` 逻辑保持不变，builder 与 `LineIndex::build` 对拍；运行全部 source/watch/内存源/编码切换/inspect 既有测试。
- **[TOCTOU/文件变化]** → 单趟用同一次 canonical 打开/mmap 完成校验+索引，减少旧两次 open/mmap 窗口；后续仍按既有 `read_meta`/watch 处理磁盘变化，不新增承诺。
- **[绕过未提交改动风险]** → 实现阶段仅最小局部 diff（state 约 1740–1777、host 约 1155–1178、source/text_validation 新增/局部），不格式化/回滚其它改动，不 commit。

## 对抗式复核（先假设自己错了）

1. **“单趟输出真的与 `LineIndex::build` 每字节相同吗？”** 对照 build 源码：空/仅 BOM `bom_len>=size` 直接返回空（`next_checkpoint=bom_len+1MiB`）；首点 `{bom_len,0}`；每个换行先 `line_count+=1`；EOF 换行不建点；非 EOF 换行 `next >= next_cp` 才建点且 `while` 追平；非换行结尾最后补 1 行。SSE2 向量内必须用 `base_line + popcount(mask_before_bit) + 1`，不能用已加完整向量计数后的 line_count；测试覆盖同一向量多个换行跨阈值。慢路径验证 UTF-8 多字节跨块 `offset_base`/pending 与 BOM 跳过后的原始偏移。共享 builder + 全字段对拍是证据。
2. **“进度回退时会不会从 85 跳回 0？”** 旧 `validate_log_file_with_progress` 在 quick 为 valid 时 `callback(85)` 返回；否则调用 full inspect，其 scan 先 `callback(0)→full_progress=85`，因此 raw 序列含重复 85 而非倒挂。新入口必须：非 UTF8 在发任何回调前直接委托旧函数；UTF8 快速失败复用 quick outcome 后进入既有 full inspect（不重跑 quick）；候选替代编码 quick valid 时不进入 full 且只报一次 85（随后 Session 100）。测试逐项比较 `Vec<u32>`（含重复值与次数）锁定。
3. **“`inspect_log_file` 真的没建索引吗？”** `inspect_internal` 走无 sink 路径；加 `#[cfg(test)]` 观察者激活计数并在 inspect/`inspect_text_file`/转换/strings 测试断言为 0，打开合法 UTF-8 时为 >0；release 不编译计数。
4. **“非法 UTF-8 会不会三次扫描？”** 非 UTF8 主编码零预扫直接旧路径 2 次（quick+full，旧行为）；UTF8 主编码非法复用 quick 结果 + 旧 full = 2 次（与旧相同）；若复用导致 inspection/`snapshot` 字段任何差异，放弃复用直接委托旧 validate（仍是旧 2 次）以保字段等价。测试/基准含显式 `utf-8` 非法与 auto 替代 valid 两类。
5. **“‘空/仅 BOM’进度/行数/字段会不会不一致？”** 空文件 quick 回调仅 `[0]` 再显式 85、Session100；仅 BOM 3 字节一块 `pct=100→85` 再显式 85；LineIndex 两者均 0 行、0 检查点、bom_len 0/3、next_checkpoint `1MiB`/`3+1MiB`；inspection preview 空、truncated false、encoding source fallback/bom；测试固定断言。
6. **“gzip/符号链接/相对路径清理会不会坏？”** `SourceFile.path` 保留原 read_path（含 `.loglayer/decompressed` 组件）而打开用 canonical；Session cleanup 用局部 read_path 不变；host cleanup_failed_open 用 source.path 原值可识别 decompressed；测试相对/符号链接/gzip 合法与校验失败清理。
7. **“watch/编码切换/read-only 会不会被改语义？”** 只有 state Session open 与 host SetFileEncoding 两处替换内部段；watch/open_incremental/cutoff_view/reindex/inspect/conversion/CLI 预检不动；SetFileEncoding 仍 compute_plan cancel + commit 栅栏 + settle 回滚；全部既有测试回归。
8. **“性能收益会不会被指纹/小文件吃掉？”** 基线显示 256KB/4MB 主要由 ≤512KiB 全量指纹/SHA 或采样指纹主导；新路径只省第二趟校验/索引扫描，要求 256KB/4MB 与回退路径中位数不显著退化（≤10% 噪声），1.3GB 中位数下降 ≥25%，基准记录原始值/冷热缓存/命令。

## 性能基线（Phase 1 真实测量）

环境：WSL2 Linux；`/tmp/opencode` 位于 `/dev/sdd` ext4；Intel Core i5-13400（16 逻辑线程）；11GiB 内存；`rustc 1.101.0`；release 构建；系统页缓存已预热（大文件先运行热身）。测量程序为临时 example（运行后已删除，不入库）；`validation_bench` 为仓库现有示例。

```bash
cargo run --release --quiet -p loglayer-core --example validation_bench -- /tmp/opencode/large_test.log
```

1.3GB fixture：`/tmp/opencode/large_test.log` = 1,311,409,579 字节，22,919,353 行，ASCII CRLF（1251 个检查点含首项）。多次原始值：

- `validation_bench`：`index` 281.2ms / 192.8ms / 175.0ms；`validate` 258.9、259.5、291.1、271.2、256.7、266.8ms；`validate+index` 441.7、426.8、449.6ms。
- 临时分项 probe（3 轮中位数）：`validate_log_file` 256.8ms（raw 264.1/256.8/252.8）；`SourceFile::open` 173.8ms（173.8/174.2/173.8）；`validate+open` 451.9ms（451.9/453.5/447.4）；`inspect_log_file`（含全文件 SHA-256 快照）4047.1ms；打开+mmap 0.024ms；64KiB `detect_encoding` 0.030ms；纯 `LineIndex::build` 167.2ms；按 `open - (mmap+detect+index)` 估算内容采样指纹+构造约 6.5ms。
- 单趟 ASCII 原型（临时 `_phase1_validation_probe`，与共享算法相同的 SSE2 校验+换行/控制字符统计+检查点构建，仅测 scan 本身，不含指纹/SHA 与真实 `TextInspection` 构造）：中位数 275.5ms（raw 275.5/273.6/277.6；另一轮 285.0/295.1/302.0ms 波动）；校验产物 `lines=22,919,353`、`checkpoints=1,251`、`controls=0`、`preview_len=4096`、`preview_truncated=true` 与 `LineIndex::build` 及 `validate_log_file` 完全一致（含检查点逐项相等、BOM 长度相等）。
- 收益估计：新路径 = 单趟扫描（~275–295ms）+ mmap/检测（~0.05ms）+ 指纹与构造（~6.5ms）≈ **282–302ms**（相对旧 `validate+index` 426.8–451.9ms 节省约 **145–165ms，约 32–37%**）；目标口径取保守值：同轮 1.3GB ASCII 中位数相对旧路径下降 ≥25%，且不超过“单趟原型 scan + 指纹 + 10% 噪声”。

小文件与非 ASCII/异常编码基线（临时 probe，每项中位数 ms；`open` 为 `SourceFile::open`，`combined` 为 `validate_log_file + SourceFile::open`）：

| fixture | 大小 / 行数 | validate | open | combined | inspect | LineIndex::build | ASCII 单趟原型 scan |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII LF 256KB | 262,140 B / 3,084 行 | 0.086 | 0.799 | 0.880 | 0.832 | 0.021 | 0.053 |
| ASCII LF 4MB | 4,194,240 B / 49,344 行 | 0.924 | 1.939 | 2.857 | 13.019 | 0.352 | 0.854 |
| ASCII CRLF 4MB | 4,194,220 B / 48,770 行 | 0.918 | 1.937 | 2.930 | 12.888 | 0.359 | 0.876 |
| ASCII CRLF 8MB | 8,388,526 B / 97,541 行 | 1.749 | 2.507 | 4.442 | 26.459 | 0.841 | 1.800 |
| UTF-8 CJK 8MB | 8,388,604 B / 85,598 行 | 8.245 | 2.444 | 10.515 | 31.801 | 0.630 | 非 ASCII（慢路径/回退） |
| GBK 8MB | 8,388,600 B / 111,848 行 | 22.942 | 8.916 | 32.056 | 46.737 | 0.808 | 不适用（非 UTF-8 回退） |
| UTF-16 LE BOM 8MB | 8,206,202 B / 91,180 行 | 13.297 | 2.899 | 16.493 | 36.031 | 1.269 | 不适用 |
| Windows-1252 8MB | 8,388,598 B / 137,518 行 | 19.163 | 5.618 | 24.691 | 42.228 | 0.898 | 不适用 |
| 非法 UTF-8 8MB（auto 检测为 Win-1252 valid alternate） | 8,383,401 B | 21.943 | 3.121 | 25.054 | 45.045 | 0.722 | 回退旧路径（quick 替代 valid） |
| 小样本：空/仅 BOM/无尾换行 BOM/2MB 超长行/非法+NUL/二进制 | 0–2,000,007 B | 0.003–0.484 | 0.002–1.634 | 0.005–2.146 | 0.003–6.043 | 0–0.076 | 逐字段/检查点匹配（长行 2 行 2 检查点） |

说明：GBK/Windows-1252 的 validate 主要包含 chardetng 样本检测（probe 单测 detect 分别约 6.38ms / 3.16ms）；小文件 `open` 主要受 ≤512KiB 全量 `content_fingerprint`（SHA-256）影响；4MB 文件指纹采样约 0.5MB 也占明显比例。单趟对 256KB 收益有限（约 0.08ms validate），必须不退化；非 UTF-8 回退路径零新增扫描，允许中位数波动 ≤10%。

## Migration Plan

- 单次变更内完成核心与宿主两处调用点接入、对拍单测与基准复测；不涉及数据/协议迁移，可直接回滚代码恢复旧 `validate + open` 双路径。
- ATDD 顺序：先写对拍/错误/进度/清理验收测试并确认红，再实现共享 builder/观察者/入口让测试绿；最后跑 workspace 单测、基准与文档记录。
- 不修改版本号、不创建 tag、不发布、不归档；不 commit。

## Open Questions

无阻断性开放问题。非 ASCII UTF-8 观察者是否保留由 Q4 降级门禁按实现风险/收益测量决定；降级时必须记录决策并保持非 ASCII 对拍测试通过（走回退旧双趟）。
