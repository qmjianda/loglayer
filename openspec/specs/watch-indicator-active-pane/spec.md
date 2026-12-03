# watch-indicator-active-pane Specification

## Purpose

将实时监视的新增行/状态浮层限制在当前激活日志面板，避免分屏显示同一文件时浮层重复覆盖正文。

## Requirements

### Requirement: 监视浮层仅激活面板显示

系统 SHALL 只在当前激活的日志面板显示“新增 N 行/监视中”浮层；非激活面板仍保持监视和内容更新，但不显示浮层。

#### Scenario: 同文件分屏

- **WHEN** 同一文件在两个面板分屏，仅一个面板处于激活状态
- **THEN** 只有激活面板显示新增行浮层
- **AND** 非激活面板不显示重复浮层覆盖正文

#### Scenario: 切换激活面板

- **WHEN** 用户激活另一面板且该面板正在监视
- **THEN** 浮层移动到该面板
