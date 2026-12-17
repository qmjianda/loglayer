# plugin-widget-lifecycle Specification

## Purpose
TBD - created by archiving change fix-plugin-widget-poll-race. Update Purpose after archive.

## Requirements

### Requirement: 插件 Widget 轮询健壮性

插件 widget 轮询 SHALL 仅接受有限正数刷新间隔；`NaN`/`Infinity`/负值/非数字 MUST 视为不自动轮询。乱序返回的旧请求响应 MUST 被丢弃；组件卸载或 widget 列表变化后 MUST 清理定时器且忽略迟到响应。

#### Scenario: 非有限刷新间隔

- **WHEN** 插件返回 `refresh_interval` 为 `NaN` 或 `Infinity`
- **THEN** 前端不启动该 widget 的轮询定时器，不发起周期性数据请求

#### Scenario: 慢请求乱序返回

- **WHEN** 同一 widget 的旧请求晚于新请求返回
- **THEN** 状态保留新请求的数据，不被旧响应覆盖

#### Scenario: 卸载清理

- **WHEN** 使用该 hook 的组件卸载
- **THEN** 所有轮询定时器被清理，迟到响应不再更新状态
