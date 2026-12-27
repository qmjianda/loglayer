# Spec Delta

## ADDED Requirements

### Requirement: 前端统计快照整体替换避免陈旧图层分布

收到 `statsFinished(fileId, stats)` 时，前端 MUST 用该完整快照替换目标文件的 `layerStats`，MUST NOT 与旧 `layerStats` 合并；同时 MUST 保留该文件已有其它缓存字段（如 `searchMatchCount`）且不影响其它文件。被移除/禁用图层或清空搜索后的键 MUST 从 `layerStats` 消失，Overview Ruler 与图层计数徽章不再显示陈旧分布。

#### Scenario: 删除图层或清空搜索后不残留

- **WHEN** 文件 `f1` 旧统计含 `l1` 与 `search`，新快照仅含 `l1`
- **THEN** 更新后 `f1.layerStats` 仅含 `l1`
- **AND** `search` 不再出现在 Overview Ruler/图层统计中

#### Scenario: 保留其它文件与搜索计数

- **WHEN** 更新 `f1` 的统计快照且 `f1.searchMatchCount=3`、另有 `f2` 缓存
- **THEN** `f1.searchMatchCount` 保持 3，`f2` 缓存不变，且新快照对象不与传入 map 共享引用
