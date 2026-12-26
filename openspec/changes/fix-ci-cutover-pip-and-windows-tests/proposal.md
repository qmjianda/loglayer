# Proposal

## Why

原生 Rust 本地引擎重写归档后，仓库已移除 Python 后端与 `pyproject.toml`/`requirements.txt`，但 CI 工作流与部分 Rust 单测仍保留旧前提，导致主线切换 PR #125 的 CI 变红（Linux 本地未暴露）：

1. `ci.yml`（coverage job）、`e2e.yml`、`heavy-e2e.yml` 的 `actions/setup-python` 仍启用 `cache: 'pip'`；setup-python 找不到 `requirements.txt`/`pyproject.toml` 时直接失败，PR 的 light E2E 与改动行覆盖率 job 在安装步骤前即红（run 51978899840 / 51978899754）。
2. Windows runner 上 `cargo test --workspace` 4 个用例失败（run 51978899754 job Rust windows-latest）：`std::fs::write` 截断/改写仍被会话 `mmap` 持有的文件时返回 `ERROR_USER_MAPPED_FILE (1224)`；Linux 允许而 Windows 不允许。涉及 `host::tests::bookmark_anchors_relocate_survive_append_and_mark_dangling_on_replace`、`host::tests::immediate_reopen_after_close_discards_old_plan_result`、`state::persistence_tests::source_versions_track_identity_size_fingerprint_and_encoding`、`watch::tests::rewrite_truncate_and_replace_detect_changes`。

## What Changes

- 移除 `ci.yml`、`e2e.yml`、`heavy-e2e.yml` 中 `setup-python` 的 `cache: 'pip'`（依赖仍显式 `pip install`，不需要 Python 项目文件），并在工作流中注明原因。
- 让 Rust 单测兼容 Windows 文件映射限制，同时不降低 Unix 场景覆盖：
  - `state.rs` 版本测试在改写/追加前释放旧会话映射；
  - `host.rs` 关闭后立即重开竞态用例改用新临时文件验证旧任务结果丢弃（不再原地截断旧文件）；
  - `host.rs` 书签原地替换悬空验证与 `watch.rs` 原地重写/截断/替换检测用例仅在 `#[cfg(unix)]` 运行并注明 Windows 限制。

## Capabilities

### Modified Capabilities

- `ci-pipeline`：CI 不依赖已移除的 Python 工程文件；Windows Rust 单测遵守文件映射平台限制。

## Impact

- CI：`.github/workflows/ci.yml`、`.github/workflows/e2e.yml`、`.github/workflows/heavy-e2e.yml`
- 测试：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`、`crates/loglayer-local/src/watch.rs`
- 不改产品行为、不改版本号。
