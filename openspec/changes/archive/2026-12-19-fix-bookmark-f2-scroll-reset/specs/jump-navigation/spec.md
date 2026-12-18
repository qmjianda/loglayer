# Spec Delta

## ADDED Requirements

### Requirement: F2 书签导航滚动信号按时复位

F2/Shift+F2 书签导航成功设置目标 `scrollToIndex` 后，高亮行（`highlightedIndex`）更新导致的监听重建 MUST NOT 取消 150ms 滚动信号复位定时器；150ms 后 `scrollToIndex` SHALL 复位为 null，使用户可再次触发同一书签的定位。组件卸载时 MUST 清理未触发的定时器；快速连续导航仍只保留最新目标。

#### Scenario: 高亮更新后定时复位仍生效

- **WHEN** 用户按 F2 导航到书签行 5，`highlightedIndex` 从 2 更新为 5
- **THEN** `scrollToIndex` 先设为 5
- **AND** 150ms 后复位为 null（不因 effect 重建被取消）

#### Scenario: 重复跳转同一书签

- **WHEN** 书签行定位完成后用户滚离该行，再次按 F2 命中同一书签行
- **THEN** `scrollToIndex` 从 null 再次设为该书签行并触发定位

#### Scenario: 卸载清理

- **WHEN** 150ms 内组件卸载
- **THEN** 未触发的滚动复位定时器被清理，不再调用 setState
