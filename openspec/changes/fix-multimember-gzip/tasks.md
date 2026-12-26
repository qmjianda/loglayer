# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `compressed::tests::decompresses_concatenated_gzip_members`；初始失败：拼接双成员 `.gz` 解压仅剩第一成员（13 字节 vs 期望 25 字节）。

## 2. 实现

- [x] 2.1 `decompress_to` 改用 `MultiGzDecoder` 解压全部 gzip 成员；损坏输入仍返回 `InvalidData` 并清理。

## 3. 验证

- [x] 3.1 新多成员测试与既有单成员/损坏 gzip 测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
