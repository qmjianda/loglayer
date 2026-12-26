# Proposal

## Why

文件监视把「inode 未变且文件变大」一律当作 `append` 并走增量索引 `SourceFile::open_incremental` → `LineIndex::extend`，但未确认旧前缀内容未被改写：

- 同 inode 的 copytruncate/原地重写（截断后写入更大且不同内容，日志轮转常见）会被判为 `append`，把旧索引直接接到新内容上，行数与可见行/搜索结果错乱；
- 且 `mmap` 是共享映射：同 inode 文件被原地改写后，旧 `SourceFile::data()` 也会读到新内容，无法用「旧映射 vs 新映射前缀比较」发现改写。

违反 `openspec/specs/incremental-file-watch-tail/spec.md`「不可增量更新时安全恢复：无法确认可以安全追加时 MUST NOT 将新字节接到旧索引上」与「同路径轮转即使新文件不比原文件小，只显示新文件内容，行数不计为旧文件新增行」。

先红：`cargo test -p loglayer-local larger_same_inode_rewrite` 失败——70KB 日志同 inode 改写为更大内容后 `refresh.change == "append"`（期望 `rewrite`）。

## What Changes

- `SourceFile` 打开时记录内容采样指纹（≤512KiB 全量 SHA-256；大文件取首尾 16KiB + 均匀 32 个 16KiB 窗口），内存源/cutoff 视图/增量新版本同样维护。
- `SourceFile::open_incremental` 扩展前先按旧 size 重算新文件前缀指纹，与旧指纹不一致返回新的 `CoreError::AppendConflict`，不触达 `LineIndex::extend`。
- `compute_refresh` 捕获 `AppendConflict`：改判 `change = "rewrite"` 并 `open_full` 全量重建（不把新文件行计为追加）；正常追加仍走增量路径。
- 新增核心单测与监视刷新回归测试。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：同 inode 但旧前缀被改写（即使新文件更大）必须识别为重写并安全重建。

## Impact

- 核心/宿主：`crates/loglayer-core/src/source.rs`、`crates/loglayer-local/src/watch.rs`、`crates/loglayer-local/src/host.rs`（错误映射）
- 无协议/前端变化、不改版本号。
