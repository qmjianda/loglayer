# Proposal

## Why

`incremental-file-watch-tail` 要求文件暂时不可访问时「界面明确提示暂时无法更新，仍可用的旧内容标识为上次刷新结果」，可读后自动恢复。当前 Rust 宿主只在 `CheckFileWatch` 的错误分支临时构造 `WatchState::Unavailable` 响应并广播事件，但会话没有保存该状态：

1. `Session::watch_status` 对普通文件永远返回 `WatchState::Ready`；文件消失后 `GetFileInfo`/重连快照的 `file.watch.state` 仍为 `ready`，与刚收到的事件矛盾；
2. `GetDiagnostics` 同样硬编码普通文件为 `ready`；
3. 文件恢复且元数据未变（size/mtime 与基线一致）的提前返回分支也不会把状态恢复为 `ready`。

先红：新增 `host::tests::watch_unavailable_state_persists_until_file_recovers`，初始失败：文件删除并 `CheckFileWatch` 返回 `unavailable` 后，`GetFileInfo` 的 `file.watch.state` 仍为 `Ready`（期望 `Unavailable`）。

## What Changes

- `Session` 新增 `watch_state: WatchState` 字段：压缩文件初始 `Unavailable`，普通文件初始 `Ready`；`watch_status` 使用该字段，`to_file_snapshot`/`GetFileInfo` 自动反映。
- `watch::try_commit_refresh` 成功刷新时将 `watch_state` 置回 `Ready`；`HostMsg::CommitEncoding` 重置为 `Ready`（压缩文件保持 `Unavailable`）。
- `spawn_watch_job` 的 `read_meta` 失败分支在会话实例/版本栅栏匹配时持久化 `Unavailable` 并递增会话 revision/sequence；元数据未变提前分支在恢复可读时置回 `Ready`。`build_diagnostics` 使用会话存储的 `watch_state`。
- 新增 Unix 回归测试：删除文件 → `CheckFileWatch` 与 `GetFileInfo` 均为 `unavailable`；重建文件（追加内容）→ 后续 `CheckFileWatch`/`GetFileInfo` 恢复 `ready` 且行数更新。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：不可访问状态必须持久化在会话及文件快照中，并在文件恢复可读后自动恢复 `ready`。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/watch.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
