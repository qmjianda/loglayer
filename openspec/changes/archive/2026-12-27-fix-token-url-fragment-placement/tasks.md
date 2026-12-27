# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `access::tests::url_token_is_inserted_before_fragment`；初始 `#frag&token=abc`。

## 2. 实现

- [x] 2.1 `url_with_token` 拆分 fragment，在 base 追加编码后的 token 查询参数后拼回 fragment。

## 3. 验证

- [x] 3.1 新测试与既有 token URL 测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
