# 非法日志文件确认与转换

> 能力规范：`openspec/changes/add-invalid-log-file-conversion/specs/invalid-log-file-conversion/spec.md`
> 设计：`openspec/changes/add-invalid-log-file-conversion/design.md`
> 实现：`backend/loglayer/text_validation.py`、`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/cli.py`、`frontend/src/components/InvalidLogFileDialog.tsx`

## 行为

1. **打开/切换编码前严格校验**：后端按增量解码器完整扫描文件，不使用展示路径的 `errors="replace"`。合法 UTF-8/GBK/GB18030/UTF-16LE/BE 等文件（严格解码成功且解码结果无 NUL）直接打开，不弹提示、不生成派生文件。合法 UTF-16 原始字节中的零字节解码后不是 NUL，不会被误判。
2. **结构化分类**：`inspection.status` 与错误码：
   - `valid`：直接打开；
   - `invalid_text` → `invalid_text_file`：含非法字节或解码 NUL，整体仍是文本，可转换；
   - `encoding_mismatch` → `encoding_mismatch`：另一种受支持编码可完整严格解码，返回 `candidateEncodings` 与 `recommendedEncoding`，优先切换编码而非转换；
   - `binary` → `binary_file`：二进制签名或文本比例过低，拒绝打开与转换。
3. **前端唯一提示入口**：非法结果返回前端后弹可访问确认框，展示文件、编码、统计、有损说明、策略与只读文本预览；预览通过文本节点渲染并转义控制字符/双向控制符（`dir="ltr"`），不执行脚本。取消/关闭不发起转换请求、不生成文件、不切入工作区。
4. **确认后才转换**：用户明确点击确认后，前端携带检查返回的 `snapshot` 与策略 ID 提交转换。后端重新确认文件仍可转换，并在后台线程池执行转换（有界队列/并发），流式生成严格合法 UTF-8 副本：
   - 策略 `replace-invalid-nul-v1`：每个非法字节替换为 `U+FFFD`，解码 NUL 替换为 `U+2400`，其他字符（含换行）保持不变；
   - 输出无 BOM、无 NUL，并回读复检摘要；预览与最终输出使用同一状态机，预览为输出前缀。
5. **原文件保护与快照绑定**：`snapshot` 含解析后真实路径、设备/inode、大小、mtime、截止字节 `cutoffByte` 与截止前缀 SHA-256。转换只读取 `cutoffByte` 以内内容，因此确认后追加不会进入派生文件；确认后改写、截断、替换/轮转会拒绝（`source_changed`）。原文件永不修改。
6. **受管目录与清理**：派生文件写入源文件同目录的 `.loglayer/converted/`；工作区不可写时回退到 `tempfile.gettempdir()/loglayer-<uid>/converted`。目录权限 `0700`、文件与记录权限 `0600`；同目录隐藏临时文件写入并 `fsync` 后原子重命名发布，再原子写入 `.json` 记录。失败/取消/校验失败/取消竞态会清理临时与已发布产物；启动时清理遗留临时文件及无记录派生文件。
7. **只读模式与访问控制**：转换、取消接口与派生目录写操作属于显式写操作，`--read-only` 时返回 HTTP 403；路径 API 受 `--allowed-root` 真实路径白名单限制（含 `inspect_text_file` 与 `open_file`）。只读模式仍允许只读检查接口 `POST /api/inspect_text_file`。
8. **CLI**：非交互式 `loglayer <path>` 打开非法文件时打印 `[CLI] Invalid log file: ... (<code>)` 并以非零状态退出，不启动转换、不创建 `.loglayer` 或会话。
9. **派生文件打开与追溯**：成功后前端通过正常打开流程打开派生文件，并显示“已转换 · 来源 <源文件名>”。来源元数据由派生文件旁的 `.log.json` 记录在重新打开/刷新后恢复；派生文件是只读快照，不监视源文件后续追加/轮转，展示、搜索、过滤与统计按同一合法 UTF-8 内容处理。

## 接口 schema（版本 1）

- `POST /api/open_file`、`POST /api/set_file_encoding`
  - 成功保持兼容返回 `true`；
  - 非法/二进制/编码不匹配返回 HTTP 422：`{ok:false, code, status, inspection}`；不存在/非文件/无法解压/未知编码名仍返回 `false`。
  - 失败不创建或破坏会话、工作区、缓存、监视器；切换编码失败保留原编码与原数据。
- `POST /api/inspect_text_file`（只读，无会话副作用）
  - 请求 `{file_path, encoding?}`，返回 `inspection`；未知编码 422 `{ok:false, code:"invalid_encoding", error}`，文件不存在 404 `{ok:false, code:"file_not_found", error}`。
- `inspection` 字段：
  `schemaVersion=1, status, encoding, encodingLabel, requestedEncoding, encodingSource?, invalidBytes, nulCount, maxInvalidSpan, samples[{byteOffset,line,kind,length}], convertible, policies[{id,label,description,lossy}], candidateEncodings[{id,label}], recommendedEncoding?, preview, previewTruncated, snapshot{path,device,inode,size,mtimeMs,cutoffByte,sha256}|null, reason?, alternateEncodings?, policyId?, metrics?`。
- `POST /api/convert_invalid_log`（别名 `POST /api/convert_log_file`）
  - 请求 `{file_path, encoding?, policy_id?, snapshot?}`；`snapshot` 缺省时服务端先检查，显式传入时校验 schema 并重新确认文件仍可转换。
  - 成功 `{ok:true, operation:{operationId,status:"queued",progress,...}}`；失败 `{ok:false, code, status, inspection?}`（如 `invalid_snapshot`、`not_convertible`、`unsupported_policy`、`output_unavailable`、`conversion_queue_full`）。
- `GET /api/convert_log_file/{operation_id}`
  - 返回操作 `{operationId,status,progress,fileId,sourcePath,encoding,policyId,result?,error?,code?}`；`status ∈ queued|running|succeeded|cancelled|failed`。成功 `result` 含转换记录字段与 `metadata`。
- `POST /api/convert_log_file/cancel`（别名 `POST /api/convert_invalid_log/cancel`）
  - 请求 `{operation_id}`，返回最新操作状态；未知操作 404。
- 转换记录 `.json` schema：
  `{schemaVersion:1, sourcePath, sourceSnapshot{path,device,inode,size,mtimeMs,cutoffByte,sha256}, encoding, policyId, inputBytes, outputBytes, outputSha256, replacements{invalidBytes,nulCount,total}, createdAt, outputPath, recordPath, outputFile}`。
- 进度事件：WebSocket `operationProgress`（复用现有广播，参数含操作 ID、阶段与 0–1 进度）；前端对话框同时轮询查询接口并在关闭/取消时发送取消。

## 测试追踪（规格场景 → 自动化测试）

| 规格场景 | 测试 |
| --- | --- |
| 合法多编码日志直接打开 | `tests/unit/test_invalid_log_file.py::test_legal_encodings_are_valid_even_with_zero_bytes`、`tests/e2e/test_invalid_log_conversion.py::test_legal_encodings_open_directly_without_dialog`、`tests/e2e/test_encoding_ui.py::test_gbk_file_switches_encoding_and_appends` |
| 手动选错编码优先切换 | `tests/unit/test_invalid_log_file.py::test_manual_wrong_encoding_reports_mismatch_with_candidates`、`test_encoding_switch_failure_preserves_existing_session`、`frontend/src/utils/encoding.test.ts`、`tests/e2e/test_invalid_log_conversion.py::test_encoding_mismatch_dialog_prefers_switching_without_conversion` |
| 含非法字节或 NUL 的损坏日志识别 | `tests/unit/test_invalid_log_file.py::test_corrupt_and_nul_text_are_convertible`、`test_bom_nul_offset_and_utf8_bom_is_not_encoding_mismatch`、`test_streaming_chunk_boundaries_produce_identical_inspection` |
| 二进制不提供转换 | `tests/unit/test_invalid_log_file.py::test_binary_is_rejected` |
| 前端提示、确认/取消、预览转义 | `frontend/src/components/InvalidLogFileDialog.test.tsx`、`frontend/src/utils/invalidLogFile.test.ts`、`tests/e2e/test_invalid_log_conversion.py::test_invalid_file_cancel_confirm_converted_and_traceable` |
| 非法打开无副作用/422 契约 | `tests/unit/test_invalid_log_file.py::test_open_corrupt_api_returns_422_without_side_effects`、`frontend/src/hooks/useFileManagement.invalidLog.test.tsx`、`tests/unit/test_file_encoding.py::test_set_file_encoding_rejects_unknown_without_changing_session` |
| CLI 非交互失败不转换 | `tests/unit/test_invalid_log_file.py::test_noninteractive_cli_rejects_invalid_file_without_starting_or_converting` |
| 流式转换输出与预览一致、分块边界 | `tests/unit/test_invalid_log_file.py::test_conversion_output_is_strict_utf8_without_bom_and_matches_preview`、`test_repeated_and_large_streaming_conversion_is_byte_identical`、`test_verify_derived_output_rejects_bom_tampering` |
| 源改写/截断/替换拒绝、追加截止 | `tests/unit/test_invalid_log_file.py::test_conversion_append_is_truncated_to_confirmed_cutoff`、`test_conversion_rejects_changed_or_replaced_source`、`tests/e2e/test_invalid_log_conversion.py::test_source_change_after_confirmation_rejects_without_derived_file` |
| 失败/取消清理与原子发布 | `tests/unit/test_invalid_log_file.py::test_conversion_cancel_cleans_up`、`test_conversion_cancel_after_publish_removes_artifacts`、`test_conversion_output_permissions_and_fallback_directory`、`test_conversion_service_async_lifecycle`、`tests/e2e/test_invalid_log_conversion.py::test_conversion_failure_and_cancel_are_visible_without_artifacts` |
| 只读模式/白名单/缓存权限边界 | `tests/unit/test_invalid_log_file.py::test_convert_api_rejects_read_only_and_outside_allowed_roots`、`test_read_only_blocks_conversion_and_cancel_but_allows_inspect`、`test_inspection_cache_hit_miss_and_invalidation`、`test_inspection_concurrency_is_bounded`、`test_slow_inspection_does_not_block_other_reads_or_leak_concurrent_sessions`、`test_concurrent_encoding_switch_with_close_reports_closed_session` |
| 转换后立即可搜索、来源标识、重开仍追溯 | `tests/unit/test_invalid_log_file.py::test_convert_api_then_open_derived_file`、`test_converted_metadata_describes_valid_record_and_rejects_tampered`、`frontend/src/hooks/useFileManagement.invalidLog.test.tsx`、`frontend/src/components/InspectorFileHeader.test.tsx`、`tests/e2e/test_invalid_log_conversion.py::test_invalid_file_cancel_confirm_converted_and_traceable` |
| 源后续变化不影响已打开派生文件 | `tests/e2e/test_invalid_log_conversion.py::test_invalid_file_cancel_confirm_converted_and_traceable`、`tests/e2e/test_invalid_log_conversion.py::test_legal_encodings_open_directly_without_dialog` |
| 客户端类型化错误/转换 API | `frontend/src/bridge_client.invalidLog.test.ts`、`frontend/src/utils/invalidLogFile.test.ts` |

---

*最后更新: 2026-12-26*
