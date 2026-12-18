# selection-state-isolation Specification

## Purpose
TBD - created by archiving change fix-selection-state-active-panel. Update Purpose after archive.

## Requirements

### Requirement: 选中文本状态按激活面板隔离

日志面板的原生选择监听 SHALL 仅在面板激活（`isActive`）时注册；面板失活或激活面板卸载时 MUST 调用 `onSelectedTextChange('')` 清空共享选中文本状态。非激活面板 MUST NOT 上报选择事件，其卸载 MUST NOT 清空当前激活面板的选择状态。

#### Scenario: 切换面板失活

- **WHEN** 用户在面板 A 选中文本（上报 “selected text”）后切换到面板 B，A 的 `isActive` 变为 false
- **THEN** 立即回调 `onSelectedTextChange('')` 清空状态
- **AND** 后续 `mouseup` 不再由 A 上报选择文本

#### Scenario: 激活面板卸载

- **WHEN** 当前激活面板被关闭/卸载
- **THEN** 回调 `onSelectedTextChange('')`，状态栏不再保留旧选择统计
