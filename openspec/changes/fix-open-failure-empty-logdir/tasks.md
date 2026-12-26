# Tasks

## 1. 复现（红）

- [x] 1.1 更新 `host::tests::corrupt_gzip_open_fails_without_residual_resources` 与 `valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache` 断言不存在 `.loglayer`；初始失败：两处均残留空 `.loglayer` 目录。

## 2. 实现

- [x] 2.1 `compressed::materialize_gzip` 记录 `.loglayer` 是否原已存在，失败时清理本次新建 `decompressed` 与空 `.loglayer`。
- [x] 2.2 `Session::open` 的 `cleanup_read_path` 在 `.loglayer` 为本次新建时一并删除空目录。

## 3. 验证

- [x] 3.1 两组 gzip 失败测试转绿，既有解压复用/多成员测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
