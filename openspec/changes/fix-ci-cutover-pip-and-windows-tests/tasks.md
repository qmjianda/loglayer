# Tasks

## 1. 修复与验证

- [x] 1.1 用 CI 失败日志定位根因（run 51978899840 light E2E：setup-python `cache: 'pip'` 找不到 requirements/pyproject；run 51978899754 coverage 同因；windows Rust 4 例 `ERROR_USER_MAPPED_FILE`）。
- [x] 1.2 移除 `ci.yml`/`e2e.yml`/`heavy-e2e.yml` 的 `cache: 'pip'` 并注释说明。
- [x] 1.3 修复 `state.rs`/`host.rs`/`watch.rs` 4 个 Windows 不兼容用例（释放映射 / 新临时文件 / `#[cfg(unix)]` 注明限制）。
- [ ] 1.4 本地运行 `cargo test --workspace`、`npx tsc --noEmit` 复验；推送分支等待 PR #125 的 CI 与 light E2E 全绿。
- [ ] 1.5 归档本变更（delta spec 合并入 `openspec/specs/ci-pipeline/spec.md`）。
