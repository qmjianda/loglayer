# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `gzip_write_errors_are_io_for_temp_fallback_while_corrupt_data_is_invalid` 契约测试；初始 `copy_gzip_decoded` 不存在（编译失败红）。

## 2. 实现

- [x] 2.1 新增 `copy_gzip_decoded` 分离读取错误 `InvalidData` 与写入错误 `Io`，`decompress_to` 改用它逐块复制并 flush。

## 3. 验证

- [x] 3.1 新测试及既有 compressed 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过（复跑确认无 warning）。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
