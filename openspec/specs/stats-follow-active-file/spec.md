# stats-follow-active-file 能力规范

## Purpose

定义文件统计信息的跟随行为：切 tab 后右侧文件概要随激活文件切换，首次打开时避免与索引并行的重复统计拉取，保证统计显示正确且不产生冗余请求。

## Requirements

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
