## ADDED Requirements

### Requirement: 视图计划、装饰与书签操作校验源基线

`apply_view`/`search` 计划计算、`set_decorations` 渲染层变更、书签读取与写入（`get_bookmarks`、`get_nearest_bookmark_index`、`get_nearest_bookmark_physical`、`toggle_bookmark`、`update_bookmark_comment`）以及后台图层统计 MUST 与热路径读取共享同一源基线栅栏。若文件已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致），宿主 MUST 返回可静默丢弃的 `stale` 错误或放弃过期后台统计，不得基于旧行索引提交混合计划、返回错误锚点定位、写入/持久化错误书签或发布混合统计；仅当磁盘文件在同一身份上纯追加且旧前缀指纹未改写时 MAY 继续基于旧快照服务。待 `CheckFileWatch` 刷新提交新源版本后，上述入口 MUST 恢复并可正常提交新视图/书签。常驻基线校验仍只允许 O(1) 元数据检查。

#### Scenario: 同大小原地改写后拒绝视图/搜索/装饰与书签操作

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `apply_view`、`search`、`set_decorations`、`get_bookmarks`、`get_nearest_bookmark_index`、`toggle_bookmark`、`update_bookmark_comment` 均返回 `stale` 错误
- **AND** 被拒绝的切换/评论不改变内存或持久化书签
- **AND** `CheckFileWatch` 刷新提交后视图、搜索与书签操作恢复可用并反映新内容

#### Scenario: 计划计算期间源变化丢弃提交

- **WHEN** `apply_view`/`search` 计划任务在后台计算期间磁盘源被替换或原地改写，随后 `CommitPlan` 到达
- **THEN** 宿主清理当前任务取消令牌并返回 `stale`
- **AND** 不提交混合计划、不写入计划缓存、不广播新的 `PipelineFinished`

#### Scenario: 安全追加仍服务旧快照

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行，旧前缀字节未改写，尚未触发监视刷新
- **THEN** `apply_view`、`set_decorations` 与书签读取/写入仍可基于旧快照正常完成
- **AND** 监视刷新提交后切换到包含新行的新版本

#### Scenario: 后台统计不发布陈旧混合结果

- **WHEN** 后台图层统计计算或发布前源基线变为陈旧
- **THEN** 宿主放弃该次统计并不发布 `statsFinished`
- **AND** 不影响其他会话/文件统计
