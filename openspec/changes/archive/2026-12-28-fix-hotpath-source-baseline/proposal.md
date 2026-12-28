# Proposal

## Why

热路径读取（`read_visible_lines`/`read_display_rows`/`get_lines_by_indices`/`get_search_results_page`）直接按会话内旧行索引读取 `SourceFile` 映射，不校验磁盘文件是否仍与打开/上次刷新时的基线一致。外部进程在 `CheckFileWatch` 刷新提交前原地改写（尤其同 inode 同大小改写）时，旧索引会切分新字节并返回新旧混合内容；外部轮转替换后仍会返回旧文件内容。`read_display_rows`（折叠视图主读取路径）与级别统计同样受影响。导出已有一致性基线，但热读路径缺失同源防线，违反 `revisioned-workspace-state` 过期视图丢弃与 `incremental-file-watch-tail` 刷新前旧视图一致的要求。

## What Changes

- `Session` 新增轻量源基线判定 `source_baseline_state()`：
  - 常驻路径只做一次 O(1) 元数据 `stat`（size/mtime/ctime/dev/ino）对比，不读取或哈希文件内容；
  - 元数据变化时仅在确认同一文件身份且大小增长时做一次有界（≤512KiB 采样）旧前缀指纹校验，以识别安全追加；
  - 每次安全追加的元数据结果缓存于 `verified_append_meta`，刷新/编码提交后清空，避免追加窗口内重复采样；
  - 替换、截断、同大小改写或旧前缀不一致判定为 `Stale`（压缩派生源保持不可变快照语义）。
- `ensure_source_baseline_for_read` 共享栅栏接入 `ReadVisibleLines`、`ReadDisplayRows`、`GetLinesByIndices`、`GetSearchResultsPage`、`GetLogLevelStats`：基线不一致返回 `Stale`（前端静默丢弃并按既有重试/监视刷新恢复）；纯追加且旧前缀未改写的旧快照仍可读，刷新提交后返回新内容。
- 先红后绿回归：同大小原地改写、外部替换、安全追加与刷新恢复；共享判定与快照缓存看护。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：新增「热路径内容读取校验源基线并在刷新前拒绝混合视图」Requirement。

## Impact

- 宿主：`crates/loglayer-local/src/{state,watch,host}.rs`
- 无协议/前端/README/HelpPanel/版本号/依赖变化。
