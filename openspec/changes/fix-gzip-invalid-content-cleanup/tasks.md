# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache`；初始失败：合法 gzip 解压出的非法日志校验失败后 `.loglayer/decompressed/<id>.log` 残留。

## 2. 实现

- [x] 2.1 `Session::open` 增加 `cleanup_read_path`，仅压缩源失败时删除派生缓存文件并尝试移除空 `decompressed` 目录。
- [x] 2.2 校验错误/状态非 valid/`SourceFile::open` 错误分支统一清理。

## 3. 验证

- [x] 3.1 新测试（非法内容 + 未知编码）转绿，既有损坏 gzip 清理测试保持通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
