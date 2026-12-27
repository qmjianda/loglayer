# Proposal

## Why

文件监视的追加路径把旧前缀指纹校验（是否被原地改写）绑定在 `snapshot.source.size >= 65536` 的增量分支上；小于 64KiB 的文件被同 inode 截断后重写为更大内容时，前缀已被改写却仍被归类为 `append`：

- `compute_refresh` 对 `<64KiB` 的追加只做全量重开 `open_full`，未校验旧前缀内容指纹，判定 `change = "append"`；
- `try_commit_refresh` 据此累加 `appended_total = new_lines - old_lines`、禁止 `watch_generation` 递增与 `appended_total` 清空；
- 前端依据 `appendedTotal` 显示“新增 N 行”提示而非重写/恢复语义，违反 `incremental-file-watch-tail`“前缀不一致必须按 rewrite 全量重建并重置新增行计数”的要求（该要求未限定文件大小）。

## What Changes

- 核心 `SourceFile` 新增共享前缀指纹校验 `content_prefix_matches` / `prefix_matches_fingerprint(prefix_len, expected)`，`open_incremental` 与全量重开路径共用同一防线。
- `compute_refresh` 在小文件全量重开及其它非 `AppendConflict` 回退后校验旧前缀指纹：不一致时把 `change` 纠正为 `rewrite`，从而在提交时重置 `appended_total` 并递增 `watch_generation`。
- 新增先红后绿回归：watch 单元测试（小文件同 inode 更大重写 → `rewrite`、提交后 `appended_total=0`）与宿主 `CheckFileWatch` 端到端测试（`change="rewrite"`、`appendedTotal=0`）；核心共享前缀校验边界单测。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：新增「小文件同 inode 重写同样按 rewrite 归类」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`
- 宿主：`crates/loglayer-local/src/watch.rs`、`crates/loglayer-local/src/host.rs`（测试）
- 协议/前端/版本号/依赖无变化
