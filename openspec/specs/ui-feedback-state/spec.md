# ui-feedback-state Specification

## Purpose
TBD - created by archiving change fix-feedback-timer-cleanup. Update Purpose after archive.

## Requirements

### Requirement: 短时反馈状态定时器管理

复制成功与预设保存成功等短时反馈状态 SHALL 在重复触发时取消旧定时器，使新的成功状态从最新触发时刻重新计时；组件/hook 卸载时 SHALL 清理未触发的定时器，MUST NOT 在卸载后更新状态。

#### Scenario: 连续复制路径

- **WHEN** 用户在 1.5 秒内连续两次复制完整路径
- **THEN** 第一次定时器不提前清除第二次的成功提示
- **AND** 成功提示在第二次触发 1.5 秒后恢复为“复制完整路径”

#### Scenario: 连续保存预设

- **WHEN** 用户在 1 秒内连续两次保存图层预设
- **THEN** 已保存状态在第二次触发 1 秒后才恢复 idle

#### Scenario: 卸载清理

- **WHEN** 反馈状态展示期间组件或 hook 卸载
- **THEN** 对应定时器被清理，不再触发状态更新
