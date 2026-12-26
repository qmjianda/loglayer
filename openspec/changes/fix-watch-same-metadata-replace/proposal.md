# Proposal

## Why

`incremental-file-watch-tail` 要求同路径轮转/替换即使新文件不比原文件小也必须被识别为 `replace` 并重读新内容。`spawn_watch_job` 的提前返回“未变化”分支只比较 `meta.size` 与 `meta.mtime_ns`，忽略了文件身份（dev/ino）：

- 当路径被替换为**大小相同且 mtime 相同**（如配合 `cp -p`/`mv` 保留时间戳）的新 inode 文件时，`CheckFileWatch` 误判未变化，直接返回旧状态；
- 后续 `ReadVisibleLines` 仍读取旧 mmap 内容，`watch_change` 不会变为 `replace`。

先红：新增 `host::tests::watch_detects_replacement_with_same_size_and_mtime`，初始失败：替换后读取行仍为 `"alpha"`（期望 `"bravo"`）。

## What Changes

- `spawn_watch_job` 的未变化快速路径补充身份比较：`meta.dev == snapshot.file_dev && meta.ino == snapshot.file_ino`；身份变化时进入 `compute_refresh`，由 `identity_changed` 判定为 `replace` 并重读内容。
- 新增 Unix 回归测试：创建同大小新文件、用 `File::set_modified` 写回旧 mtime 后 rename 替换，`CheckFileWatch` 后行内容为 `"bravo"` 且 `watch.change == "replace"`。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：同路径轮转/替换判定必须同时考虑文件身份，不得因 size/mtime 相同而误判为未变化。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
