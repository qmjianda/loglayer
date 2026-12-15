# filterbar-processing-summaries Specification

## Purpose

过滤条为启用的 RANGE 图层显示 `start ~ end`，为 TRANSFORM 图层显示 `find → replace`（替换为空显示“空”）；关键配置缺失时回退图层名称，保持选中/移除行为。

## Requirements

### Requirement: 过滤条展示范围与替换摘要

`FilterBar` SHALL 为启用的 RANGE 图层显示 `start ~ end`，为 TRANSFORM 图层显示 `find → replace`（替换为空显示“空”）。配置缺失或非法时 MUST 回退图层名称，不影响选中/移除。

#### Scenario: 范围摘要

- **WHEN** RANGE 配置 `start=10,end=20`
- **THEN** 过滤条显示“范围图层：10 ~ 20”

#### Scenario: 替换摘要

- **WHEN** TRANSFORM 配置 `find="secret",replace="***"`
- **THEN** 过滤条显示“替换图层：secret → ***”

#### Scenario: 缺失配置

- **WHEN** RANGE/TRANSFORM 未填写关键配置
- **THEN** 仅显示图层名称
