# Spec Delta

## ADDED Requirements

### Requirement: 搜索配置变化或匹配总数收缩时重置当前匹配

同一文件同一查询下，用户修改搜索配置（正则/大小写/整字/模式）且实际值发生变化时，系统 MUST 将该面板的 `currentMatchRank` 与 `currentMatchIndex` 重置为 -1，并在新配置管线完成后自动定位首条匹配；相同配置值的重复 patch MUST NOT 重置当前匹配；不同面板的当前匹配状态 MUST 互不影响。匹配总数 `searchMatchCount` 在同一文件/面板上下文内发生变化后，若新匹配数为 0 或当前 rank 不小于新匹配数，MUST 将当前匹配重置为 -1，不得显示大于匹配总数的序号或指向旧匹配行；切换文件/面板 MUST 保留各面板原有搜索状态，不因上下文切换误触发收缩重置。

#### Scenario: 同查询切换大小写配置重置越界 rank

- **WHEN** 查询 `ERROR` 忽略大小写匹配 100 条且当前 rank=90，用户开启大小写敏感使匹配数变为 10
- **THEN** 当前 rank/index 立即重置为 -1
- **AND** 新配置同步后自动定位首条匹配，界面显示 `1 / 10`，不再显示 `91 / 10`

#### Scenario: 匹配总数收缩时收敛越界匹配

- **WHEN** 同一文件/面板当前 rank=90 且匹配总数为 100，随后匹配总数收缩为 10（或 0）
- **THEN** 当前 rank/index 重置为 -1，不保留越界匹配

#### Scenario: 相同配置 patch 与面板切换不误重置

- **WHEN** `setConfig` 传入与当前配置相同的值，或用户在面板之间切换
- **THEN** 当前匹配 rank/index 保持不变
