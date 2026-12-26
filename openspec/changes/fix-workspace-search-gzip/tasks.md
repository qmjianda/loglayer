# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::workspace_search_matches_decompressed_gzip_log_content`；初始失败：`search_workspace` 返回 `files: []`（total=0，期望 1），因 `.gz` 被直接按压缩字节搜索未解压。
- [x] 1.2 同时新增 `workspace_search_and_folder_listing_do_not_follow_symlinks_outside_allowed_root` 作为白名单符号链接逃逸回归守卫（当前实现已通过：`DirEntry::metadata` 不跟随符号链接）。

## 2. 实现

- [x] 2.1 `search_workspace_impl` 对 `.gz` 先 `materialize_gzip(&path, Some(root))` 解压，再 `SourceFile::open(解压路径, 原始路径, compressed=true, ...)` 搜索；结果保持原始 `.gz` 路径/文件名与解压文本行号/内容；损坏 `.gz` 跳过。
- [x] 2.2 `loglayer-local` dev-dependencies 增加 `flate2.workspace = true` 用于 gzip fixture。

## 3. 验证

- [x] 3.1 新 `.gz` 搜索测试与既有工作区搜索/压缩日志测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
