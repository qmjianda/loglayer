# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `token_resolution_trims_whitespace_for_cli_and_env`；初始 `AccessPolicy::resolve` 保留 `"  secret-token  "`（期望 `"secret-token"`）。

## 2. 实现

- [x] 2.1 新增 `resolve_token(cli_token, env_token)`：CLI 优先（含空白/空串）、trim、空串过滤。
- [x] 2.2 `AccessPolicy::resolve` 改用 `resolve_token(token, env::var("LOGLAYER_TOKEN").ok())`。
- [x] 2.3 新增 `token_resolution_prefers_explicit_cli_even_when_blank` 覆盖优先级与空白边界。

## 3. 验证

- [x] 3.1 目标测试转绿且既有 access 测试通过。
- [x] 3.2 `cargo test --workspace`（207 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
