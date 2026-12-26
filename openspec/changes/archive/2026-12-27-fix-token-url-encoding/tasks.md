# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `access::tests::url_token_percent_encodes_reserved_characters`；旧实现输出未编码原文失败。

## 2. 实现

- [x] 2.1 `encode_query_component` + `url_with_token` 编码令牌；既有简单令牌/无令牌行为不变。

## 3. 验证

- [x] 3.1 新旧 `url_token*` 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
