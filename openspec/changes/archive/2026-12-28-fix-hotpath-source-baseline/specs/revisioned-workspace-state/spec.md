## ADDED Requirements

### Requirement: 热路径内容读取校验源基线并在刷新前拒绝混合视图

`read_visible_lines`、`read_display_rows`、`get_lines_by_indices`、`get_search_results_page`、`get_log_level_stats` 等读取会话源内容的热路径 MUST 在读取前校验会话记录的源基线（文件身份、大小、mtime、ctime）与磁盘当前文件一致。若文件已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致），宿主 MUST 返回可静默丢弃的 `stale` 错误而不得返回基于旧行索引切分新字节的混合/陈旧内容；待 `CheckFileWatch` 刷新提交新源版本后，同一读取 MUST 恢复并返回新版本内容。仅当磁盘文件在同一身份上纯追加且旧前缀指纹未改写时，MAY 继续返回旧快照（新文件的一致前缀）。元数据未变化时基线校验仅允许 O(1) 元数据检查，不得每次读取采样全文或 512KiB 内容指纹。

#### Scenario: 同大小原地改写后刷新前拒绝热读

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `read_visible_lines`、`read_display_rows`、`get_lines_by_indices`、`get_search_results_page`、`get_log_level_stats` 返回 `stale` 错误而不是混合/新字节内容
- **AND** `CheckFileWatch` 刷新提交后读取返回改写后的完整新内容

#### Scenario: 外部轮转替换后刷新前拒绝陈旧热读

- **WHEN** 已打开日志路径被外部替换为不同 inode 的新文件，且旧会话快照仍映射原 inode
- **THEN** `read_visible_lines` 与 `read_display_rows` 返回 `stale` 错误而不是旧文件内容
- **AND** 刷新提交后 `get_lines_by_indices` 返回新文件内容

#### Scenario: 安全追加在刷新前保留旧一致快照

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行，旧前缀字节未改写，尚未触发监视刷新
- **THEN** 热路径读取继续返回刷新前的旧版本内容（不含未索引的新行）
- **AND** 监视刷新提交后返回包含新行的新版本

#### Scenario: 常驻热读性能预算

- **WHEN** 源文件元数据未变化时反复执行行窗口/搜索分页/显示行读取
- **THEN** 每次基线校验只比较元数据（O(1) `stat`），不读取或哈希文件内容
- **AND** 仅在元数据变化时对旧前缀执行一次有界采样校验并按该元数据缓存结果
