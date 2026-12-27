# Proposal

## Why

监视状态从 `unavailable` 恢复时，`CheckFileWatch` 仅因 `unavailable` 且 `ctime` 变化就把“身份/size/mtime 相同”直接当作未变化快速路径恢复 `ready` 并同步新 `ctime` 基线，未校验内容是否仍与快照一致。文件在不可访问期间被同 inode 改写为同大小内容并恢复原 mtime（仅 `ctime` 与内容变化）后移回时，响应返回 `change="unchanged"` 且继续展示旧内容，违反 `incremental-file-watch-tail`「文件恢复可读后必须更新内容（即使恢复后的文件元数据与原基线相同）」要求；随后下一次正常检查 `ctime` 已同步，陈旧内容将永久保留。

## What Changes

- `CheckFileWatch` 的快速恢复路径仅在 `ctime` 未变或 `unavailable` 恢复且共享内容采样指纹仍与快照一致时生效；内容已变化时进入正常刷新流程，由 `compute_refresh` 按 `rewrite` 重建源/计划并发布 `ready`。
- 新增先红后绿宿主回归 `unavailable_recovery_refreshes_same_size_mtime_rewrite`：移走后同大小同 mtime 改写内容，恢复时必须返回 `ready`/`change="rewrite"` 且读取到新内容；原样移回未改写内容的快速恢复与单事件语义保持不变。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：补充 `unavailable` 恢复快速路径的内容指纹前提。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`
- 规格：`openspec/specs/incremental-file-watch-tail/spec.md`
- 协议/前端/版本号/依赖无变化
