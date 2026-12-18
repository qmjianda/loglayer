# Spec Delta

## ADDED Requirements

### Requirement: 跳转滚动重置定时器卸载清理

`useUIState.handleJumpToLine` 设置的滚动信号清除定时器 SHALL 在 150ms 后正常清除 `scrollToIndex`；组件卸载时 MUST 清理尚未触发的定时器，MUST NOT 在卸载后触发状态更新或残留定时器。

#### Scenario: 正常跳转后清除

- **WHEN** 调用 `handleJumpToLine(3, 10)` 并经过 150ms
- **THEN** `scrollToIndex` 为 3 后恢复为 null
- **AND** 未触发多余定时器

#### Scenario: 跳转后卸载

- **WHEN** 调用 `handleJumpToLine` 后 150ms 内组件卸载
- **THEN** 未触发的滚动重置定时器被清理
- **AND** 无残留 timer
