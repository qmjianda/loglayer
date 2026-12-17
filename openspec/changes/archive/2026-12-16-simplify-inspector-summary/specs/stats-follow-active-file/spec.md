# Spec Delta

## REMOVED Requirements

### Requirement: 切 tab 后统计随激活文件切换

**Reason**: 右侧文件摘要不再显示级别统计，前端也不再自动拉取级别统计。

**Migration**: 无需迁移；文件级统计 API 保留供后续按需能力使用。

### Requirement: 首次打开时统计正常拉取

**Reason**: 打开文件不再自动请求 `/api/log_level_stats`，避免对整文件启动额外 ripgrep 扫描。

**Migration**: 无需迁移；后续如恢复级别统计，应按需懒加载。

## ADDED Requirements

### Requirement: 打开与切换文件不自动拉取级别统计

系统 SHALL NOT 在文件打开、加载完成、文件监视更新或切换激活 tab 时自动请求 `/api/log_level_stats`；前端级别统计自动拉取链路 MUST 被移除，避免对大文件产生额外的整文件 ripgrep 扫描。

#### Scenario: 打开文件不发起级别统计请求

- **WHEN** 用户打开一个日志文件并等待日志视图可见
- **THEN** 前端不发起 `/api/log_level_stats` 请求
- **AND** 右侧操作台不展示级别统计

#### Scenario: 切换 tab 不发起级别统计请求

- **WHEN** 用户在已打开文件之间切换激活 tab
- **THEN** 前端不发起 `/api/log_level_stats` 请求
- **AND** 文件栏随激活文件切换
