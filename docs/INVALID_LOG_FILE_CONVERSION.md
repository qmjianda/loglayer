# 非法日志文件确认与转换（原生 Rust 本地引擎）

> 能力规范：`openspec/changes/add-invalid-log-file-conversion/specs/invalid-log-file-conversion/spec.md`
> 实现：`crates/loglayer-core/src/text_validation.rs`（严格解码/分类/转换/受管发布）、`crates/loglayer-local/src/conversion.rs`（后台操作与 DTO 映射）、`crates/loglayer-local/src/host.rs`（RPC 门禁）、`frontend/src/components/InvalidLogFileDialog.tsx`、`frontend/src/utils/invalidLogFile.ts`

## 行为

1. **打开/切换编码前严格校验**：`SourceFile`/`Session` 打开与 `set_file_encoding` 前由 `text_validation::validate_log_file` 对完整文件做严格解码扫描（UTF-8、UTF-16LE/BE、GBK/GB18030、Big5、Shift_JIS、EUC-JP/KR、Windows-1252/1251），不使用展示路径的替换解码。合法 UTF-8/GBK/GB18030/UTF-16LE/BE（含无 BOM 与原始字节零）直接打开，不弹提示、不生成派生文件。
2. **结构化分类**（`TextInspection` / RPC 错误码）：
   - `valid`：直接打开；
   - `invalid_text` → `invalid_text_file`：存在非法字节序列或解码得到 NUL，整体仍为文本，可转换；
   - `encoding_mismatch` → `encoding_mismatch`：另一受支持编码可完整严格解码，返回 `candidateEncodings` 与 `recommendedEncoding`，优先切换编码而不是转换；
   - `binary` → `binary_file`：二进制签名或控制/替换比例过高，拒绝直接打开与自动转换；检查结果 `convertible=true` 并提供兜底策略 `extract-printable-strings-v1`（用户显式确认后可生成可读字符串派生文本）。
3. **结构化 RPC（类型化 WebSocket `/rpc`）**：
   - `open_file` / `set_file_encoding` 失败返回带 `inspection` 的 `RpcError`（`invalid_text_file` / `encoding_mismatch` / `binary_file`）；失败不创建/破坏会话、工作区、缓存与监视；切换编码失败保留原编码与原展示。
   - `inspect_text_file { path, encoding? }`（只读）：完整严格校验并返回版本化 `TextInspectionDto`，带 `snapshot`（resolved path/device/inode/size/mtimeMs/cutoffByte/sha256）、统计、样本摘要、策略与预览；只读模式允许，仍受 token/白名单约束。
   - `convert_invalid_log { path, encoding, policyId, snapshot }`（写命令，只读模式拒绝）：提交后台转换，返回 `ConversionStarted` 操作句柄；`get_invalid_log_conversion { operationId }` 查询状态/进度/结果；`cancel_invalid_log_conversion { operationId }` 取消。队列有界（上限 8），满时返回 `conversion_queue_full`。
4. **前端提示与确认**：`openFileDetailed` 识别结构化失败并弹出可访问的 `InvalidLogFileDialog`，展示源文件、编码、非法字节/NUL/连续跨度、策略与纯文本安全预览（`formatPreviewText` 转义控制/双向控制符，预览按文本渲染不执行脚本）。取消/关闭不调用转换、不生成文件、不切工作区；用户确认后才提交转换；可切换编码重新只读检查，合法则直接打开原文件。转换中显示进度并可取消，失败显示原因并允许重试。
5. **有损转换策略**：
   - `replace-invalid-nul-v1`：每个无法解码的字节替换为 `U+FFFD`（�），解码 NUL 替换为 `U+2400`（␀），其余字符与换行（含 CRLF/UTF-16）保持不变；输出严格 UTF-8、无 BOM、无 NUL。
   - `extract-printable-strings-v1`（二进制兜底）：忽略编码，按 `strings -a` 默认规则扫描原始字节，提取连续至少 4 个可打印 ASCII 字符（`0x20–0x7E` 与 Tab `0x09`）的片段，每条结果单独成行写入严格 UTF-8 文本（无 BOM/NUL）；不提取短串与 UTF-16 宽字符，会丢失上下文并可能混入二进制噪声，原文件不变。
6. **快照绑定与原文件保护**：确认时绑定文件设备/inode/大小/mtime/截止字节与 SHA-256；转换只读取确认截止字节前缀，后续追加不进入派生文件；确认后改写（摘要不匹配）、截断、替换/轮转（inode/设备变化）拒绝转换（`source_changed`）且不留下派生文件。原文件永不修改。
7. **受管发布与清理**：派生文件优先写入源文件同目录 `.loglayer/converted/`（目录 `0700`、文件 `0600`），不可写或符号链接逃逸源目录时回退到 `<tempdir>/loglayer-<scope>/converted`（按用户隔离、经共享安全防线校验非符号链接并收紧为私有目录）；临时文件写入后复检（严格 UTF-8、无 BOM/NUL、哈希一致）并 `fsync`，先原子重命名派生文件，再原子写入同名 `.log.json` 记录；失败/取消清理临时与已发布产物；启动时清理遗留 `.tmp-*` 与无记录孤立派生文件。
8. **派生文件打开与追溯**：转换成功后前端按普通打开流程打开派生文件并显示“已转换 · 来源 <源文件名>”；来源元数据由 `converted_metadata_for` 从派生文件旁 `.json` 记录恢复（`FileSnapshot.convertedFrom`），重新打开/刷新后仍可追溯；派生文件为合法 UTF-8、不监视源文件后续变化，展示/搜索/过滤/统计/书签与普通文件一致。
9. **CLI**：非交互 CLI 传入非法文件时打印 `[CLI] Invalid log file: <path> (<code>)` 并以非零状态退出，不启动转换、不创建 `.loglayer` 或会话。
10. **记录 schema**：转换记录 `.json` 固定 `schemaVersion=1`，含 `sourcePath`、`sourceSnapshot`、`encoding`、`policyId`、`inputBytes`、`outputBytes`、`outputSha256`、`replacements`（替换策略为 `{invalidBytes,nulCount,total}`，字符串提取策略为 `{extractedStrings,total}`）、`createdAt`、`outputPath`、`recordPath`、`outputFile`；`converted_metadata_for` 校验版本与 `outputPath`，篡改/不匹配记录被忽略。

## 测试追踪（规格场景 → 自动化测试）

| 规格场景 | 测试 |
| --- | --- |
| 合法多编码日志直接打开、二进制兜底提取策略与输出、错选编码候选、转换截断/源变化/取消清理、记录追溯、预览/输出一致 | `crates/loglayer-core/src/text_validation.rs` 单测 |
| RPC 打开/转换/派生来源追溯、只读分类、编码切换失败保留会话、不可写工作区降级与转换回退 | `crates/loglayer-local/src/host.rs` 单测（`invalid_log_*`、`encoding_switch_*`、`unavailable_workspace_*`、`read_only_*`） |
| 前端规范化/编码切换/对话框/打开流程/来源元数据 | `frontend/src/utils/invalidLogFile.test.ts`、`encoding.test.ts`、`InvalidLogFileDialog.test.tsx`、`useFileManagement.invalidLog.test.tsx`、`bridge_client.invalidLog.test.ts` |
| 合法直开、非法确认/取消/转换/搜索过滤/源追加轮转/重开追溯、二进制字符串兜底提取、编码不匹配优先切换、源变化拒绝 | `tests/e2e/test_invalid_log_conversion.py`、`tests/e2e/test_encoding_ui.py` |

---

*最后更新: 2026-12-31*
