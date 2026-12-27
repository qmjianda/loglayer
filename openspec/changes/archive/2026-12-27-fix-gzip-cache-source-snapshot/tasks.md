# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `compressed::tests::same_size_same_mtime_content_change_rebuilds_gzip_cache`；旧实现复用陈旧缓存读到 `first line`（期望 `other line`）。
- [x] 1.2 新增宿主端到端 `host::tests::gzip_open_rebuilds_cache_after_same_size_same_mtime_content_change` 覆盖 `open_file` 路径。

## 2. 实现

- [x] 2.1 `source.rs` 抽出共享采样策略并新增 `file_content_fingerprint`（不整读大文件）+ 大/小文件与 `content_fingerprint` 一致性单测。
- [x] 2.2 `compressed::source_ids` 快照键纳入内容采样指纹与平台文件身份（Unix dev/ino/ctime、Windows creation_time）。

## 3. 验证

- [x] 3.1 目标测试先红后绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
