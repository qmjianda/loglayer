# e2e-deterministic-panel-waits Specification

## Purpose
文件面板容器暴露路径与加载状态属性；E2E helper 按目标文件路径等待面板 ready 且可见并返回其日志视图，取代任意可见视图/同名 tab 的模糊等待。

## Requirements

### Requirement: E2E 按目标文件定位日志面板

E2E helper SHALL 根据文件路径等待对应文件面板进入 ready 且可见，并返回该面板内的日志视图 locator；不再仅匹配任意可见日志视图或任意同名 tab。

#### Scenario: 多文件打开状态

- **WHEN** 已打开 first.log 后打开 second.log
- **THEN** helper 等待 second.log 面板 ready 且可见后再继续断言

#### Scenario: 工作区搜索结果打开

- **WHEN** 点击工作区搜索结果打开 b.log
- **THEN** 测试在 b.log 的面板内等待并断言目标日志行与高亮
