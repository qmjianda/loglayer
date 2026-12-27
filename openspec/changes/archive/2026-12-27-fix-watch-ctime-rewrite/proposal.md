# Proposal

## Why

监视未变化快速路径与刷新栅栏仅比较 `size + mtime_ns + dev/ino`，没有比较 Unix `ctime_ns`。同 inode 原地改写为不同内容且保持相同大小，并恢复原 mtime（备份恢复、保留时间戳同步/脚本写入、`touch -r` 等）时四项全部相同，宿主直接返回 `unchanged`，不重建源与计划，界面持续显示旧 mmap 内容且无变化提示。

旧 Python `file_watch._fingerprint(info) = (st_size, st_mtime_ns, st_ctime_ns)` 且 `_classify_handle` 在同大小但 fingerprint 不同时判定 `rewrite`；Linux 上同 inode 内容改写即使恢复 mtime，`ctime` 也必然推进。`incremental-file-watch-tail` 要求无法确认未变化时不得沿用旧视图。

先红：新增 Unix 宿主测试 `watch_detects_same_size_inplace_rewrite_with_restored_mtime`；同 inode 写入同大小 `bravo\n` 并恢复旧 mtime 后 `CheckFileWatch` 返回 `change="unchanged"`（期望 `"rewrite"`），行内容仍为 `alpha`（期望 `bravo`）。

## What Changes

- `WatchMeta`/`WatchSnapshot`/`Session` 增加 `ctime_ns`：Unix 由 `MetadataExt::ctime()*1e9 + ctime_nsec()` 计算，非 Unix 为 0；`Session::open_with_progress` 复用 `watch::read_meta` 初始化全部文件元数据。
- `CheckFileWatch` 未变化快速路径、快速路径恢复栅栏、刷新前 stale 栅栏、缺失文件同源检查以及 `try_commit_refresh` 栅栏均纳入 `ctime_ns` 比较；ctime 变化但 size 相同会进入 `compute_refresh` 判定 `rewrite` 并重建源/计划。文件从 `unavailable` 恢复且 size/mtime/身份与原基线一致时沿用快速恢复并同步新 ctime 基线，避免 rename 改变 ctime 导致无谓重建/重复事件。
- 新增测试覆盖同大小同 mtime 原地改写检测；既有同大小同 mtime 新 inode 替换、追加和快速恢复测试保持通过。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：监视未变化快速路径必须同时验证文件变更时间（ctime）；同大小同 mtime 的原地改写必须检测为 rewrite 并刷新内容。

## Impact

- 本地宿主：`crates/loglayer-local/src/{watch.rs,state.rs,host.rs}`
- 无协议/前端变化、不改版本号。
