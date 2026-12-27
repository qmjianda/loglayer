# Spec Delta

## ADDED Requirements

### Requirement: 搜索过滤模式匹配集与可见集收敛一致

当搜索处于过滤模式且查询非空时，`PlanResult.matches` MUST 等于 `base_visible ∩ raw_matches`（与 `visible` 为同一集合），被 FILTER/LEVEL/JSON_FIELD/TIME 等基础过滤隐藏的搜索命中 MUST NOT 计入匹配计数、rank 导航或结果分页。高亮模式 MUST 保持全文件原始匹配集且 `visible` 为基础过滤集。增量追加后的过滤模式匹配集 MUST 与全量重算一致。

#### Scenario: 过滤模式下图层隐藏全部命中

- **WHEN** FILTER 图层保留 `ERROR` 行，搜索 `INFO` 且模式为过滤
- **THEN** 可见集为空且 `matches` 为空
- **AND** 匹配计数为 0

#### Scenario: 过滤模式保留交集命中

- **WHEN** FILTER 图层保留 `ERROR` 行，搜索 `alpha`（仅命中 `ERROR alpha`）且模式为过滤
- **THEN** 可见集与 `matches` 均为 `[0]`

#### Scenario: 高亮模式不收敛匹配集

- **WHEN** 同样 FILTER(`ERROR`) 图层下搜索 `INFO` 但模式为高亮
- **THEN** 可见集为 `ERROR` 行 `[0,2,4]`
- **AND** `matches` 仍为全文件原始命中 `[1,3,5]`
