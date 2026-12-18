# ui-drag-lifecycle Specification

## Purpose
TBD - created by archiving change fix-drag-listener-unmount-cleanup. Update Purpose after archive.

## Requirements

### Requirement: 全局拖拽监听会话生命周期

调整侧栏宽度、检视台宽度、配置区高度、查找条宽度等拖拽会话 SHALL 通过统一会话管理 `mousemove`/`mouseup` 监听：`mouseup` 后移除监听并执行结束回调；拖拽过程中组件卸载时 MUST 自动移除在途监听，不得遗留全局监听或更新已卸载组件状态。

#### Scenario: 正常拖拽

- **WHEN** 用户在拖拽手柄上按下鼠标并移动、松开
- **THEN** 宽度/高度随移动实时更新
- **AND** 松开后 `mousemove` 不再触发更新

#### Scenario: 拖拽中组件卸载

- **WHEN** 拖拽开始后组件在 `mouseup` 前卸载
- **THEN** 全局 `mousemove`/`mouseup` 监听被移除
- **AND** 后续鼠标移动不再调用已卸载组件回调

#### Scenario: 重复开始拖拽

- **WHEN** 未结束时再次调用开始拖拽
- **THEN** 上一会话监听被清理，仅新会话响应移动
