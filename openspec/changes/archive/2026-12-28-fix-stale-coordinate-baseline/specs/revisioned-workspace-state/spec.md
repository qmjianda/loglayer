## ADDED Requirements

### Requirement: 索引/坐标命令共享源基线栅栏

匹配 rank 与坐标换算类会话命令（`get_search_match_index`、`get_search_match_physical`、`get_nearest_search_rank`、`get_nearest_search_rank_at_physical`、`get_search_matches_range`、`physical_to_visual_index`、`visual_to_physical_index`）MUST 与热路径内容读取共享同一源基线校验。若源文件被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致）且监视尚未刷新，宿主 MUST 返回可静默丢弃的 `stale` 错误（带 `fileId` 与 `reason=file_view_unavailable`），不得返回基于旧行索引或旧匹配位图的坐标。仅同身份纯追加且旧前缀未改写时 MAY 继续服务旧快照；`CheckFileWatch` 刷新提交新源版本后 MUST 恢复并返回新坐标。元数据未变时仅允许 O(1) 检查。

#### Scenario: 同大小原地改写后刷新前拒绝旧坐标

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容（搜索命中从第 0 行移动到第 2 行），尚未触发 `CheckFileWatch` 刷新
- **THEN** `get_search_match_index`、`get_search_match_physical`、`get_nearest_search_rank`、`get_nearest_search_rank_at_physical`、`get_search_matches_range`、`physical_to_visual_index`、`visual_to_physical_index` 均返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 不返回旧匹配行的物理或可视坐标

#### Scenario: 刷新提交后坐标命令恢复新版本坐标

- **WHEN** 上述陈旧状态下调用 `CheckFileWatch` 完成刷新并提交新源版本
- **THEN** `get_search_match_physical`、`get_search_matches_range` 与 `get_search_match_index` 返回新命中的第 2 行及其坐标
- **AND** `visual_to_physical_index` 恢复并返回新版本坐标

#### Scenario: 安全追加在刷新前保留旧坐标

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行且旧前缀字节未改写，尚未触发监视刷新
- **THEN** 匹配 rank/范围命令继续基于旧快照服务，不包含尚未索引的新增匹配行
- **AND** 监视刷新提交后坐标命令返回包含新增匹配行的新版本坐标

### Requirement: 折叠显示命令共享源基线栅栏

折叠显示相关命令（`reveal_physical_line`、`set_hidden_run_expanded`、`collapse_all_hidden_runs`）MUST 与热路径内容读取共享同一源基线校验。源文件被外部替换、截断或原地改写且监视尚未刷新时，宿主 MUST 返回可静默丢弃的 `stale` 错误（带 `fileId` 与 `reason=file_view_unavailable`），不得返回基于旧显示布局的显示行索引或修改旧折叠状态；`CheckFileWatch` 刷新提交新源版本后 MUST 恢复。安全追加且旧前缀未改写时 MAY 继续基于旧快照服务。

#### Scenario: 同大小原地改写后刷新前拒绝折叠显示操作

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `reveal_physical_line`、`set_hidden_run_expanded`、`collapse_all_hidden_runs` 均返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 旧显示布局不被修改

#### Scenario: 刷新提交后折叠定位恢复

- **WHEN** 上述陈旧状态下调用 `CheckFileWatch` 刷新提交新源版本
- **THEN** `reveal_physical_line` 恢复并返回目标物理行在新显示布局中的显示行索引
