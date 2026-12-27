# Proposal

## Why

工作区持久化以根路径作为内存 `WorkspaceDoc` 缓存键（`HashMap<PathBuf, WorkspaceDoc>`）与磁盘 `.loglayer/workspace.json` 位置。旧 Python `set_workspace_dir`/`_get_workspace_store` 均先 `os.path.abspath` 归一化；原生 Rust `AppState::workspace_root_for_read` / `workspace_root_for` 仅 `expand_tilde`，保留 `.`/`..` 等路径分量。

同一工作区通过等价路径（如 `/tmp/ws` 与 `/tmp/ws/sub/..`、相对路径）操作会生成两个不同 `PathBuf` 缓存键但指向同一磁盘文档：

- 通过路径 B 写入 `b=2` 后再经路径 A 读取 `b` 得到空值（缓存 A 仍是旧文档）；
- 随后经路径 A 写入 `c=3` 会用 A 的旧内存文档覆盖磁盘，静默丢失路径 B 写入的 `b=2`。违反 `workspace-persistence` 统一存储原子一致要求。

先红：新增 `persistence_tests::workspace_root_normalizes_dot_segments_for_single_cache_and_document`；先写 root 键 `a=1`，再经 `root/sub/..` 写 `b=2`，经 root 读取 `b` 返回 `""`（期望 `"2"`）。

## What Changes

- 新增 `normalize_absolute_path`：相对路径基于 `current_dir` 转绝对，再按组件词法消除 `.`/`..`（不解析符号链接，与旧 `os.path.abspath` 一致）。
- `workspace_root_for_read`、`workspace_root_for`、`set_workspace_dir` 及 `Session::open_with_progress` 的 `target_workspace` 统一使用该归一化；等价路径共享同一文档缓存与磁盘键。
- 新增宿主保存/读取/重启测试，验证两路径互读一致且后续写入不丢失另一路径数据。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：工作区根路径在处理前必须归一为无 `.`/`..` 的绝对路径，等价路径共享同一文档缓存与磁盘持久化。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`
- 无协议/前端变化、不改版本号。
