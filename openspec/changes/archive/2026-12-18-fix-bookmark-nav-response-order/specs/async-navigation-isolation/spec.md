# Spec Delta

## ADDED Requirements

### Requirement: 连续书签导航请求乱序丢弃

用户快速连续触发 F2/Shift+F2 书签导航时，多个 `getNearestBookmarkIndex` 请求可能乱序返回；系统 SHALL 仅应用最后一次导航请求的结果，较早请求的迟到响应 MUST 被丢弃，不得覆盖最新滚动/高亮目标。

#### Scenario: 乱序返回

- **WHEN** 用户先按 F2（请求 1 挂起）再按 Shift+F2（请求 2 挂起），请求 2 先返回目标 2，随后请求 1 返回目标 5
- **THEN** 状态应用到目标 2
- **AND** 请求 1 的迟到结果不调用 `setScrollToIndex` / `setHighlightedIndex`

#### Scenario: 旧文件请求

- **WHEN** 导航等待期间切换文件或组件卸载
- **THEN** 旧请求结果被丢弃（沿用文件隔离契约）
