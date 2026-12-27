# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::export_rejects_stale_source_after_external_replacement` / `export_rejects_same_size_in_place_rewrite`：旧实现返回旧/混合内容而非 `file_view_unavailable`。
- [x] 1.2 新增 `export_view::tests::export_aborts_when_source_changes_during_streaming` 与 `export_source_baseline_detects_changed_file` 看护流式中途变化与共享基线失效。

## 2. 实现

- [x] 2.1 核心公开 `file_content_fingerprint` 与 `SourceFile::content_fingerprint`。
- [x] 2.2 `ExportSnapshot` 捕获并前后校验源基线，`write_export` 统一两个导出 RPC；`export_logs` 失败清理输出。
- [x] 2.3 前端 `exportVisibleContent` 将 `file_view_unavailable` 转为可读中文错误。

## 3. 验证

- [x] 3.1 目标 Rust/前端测试与全量门禁通过。
- [x] 3.2 `openspec-cn validate --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI + light E2E 全绿后合并。
