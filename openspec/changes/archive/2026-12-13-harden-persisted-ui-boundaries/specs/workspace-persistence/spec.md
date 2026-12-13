# workspace-persistence Specification (Delta)

## ADDED Requirements

### Requirement: 恢复数据边界容错

系统 SHALL 在工作区会话恢复时校验持久化文件与图层结构：`files` 必须为数组；非法文件条目被跳过；`layers` 非数组视为空；单个图层缺少 `id`/`name`/`type` 时被丢弃，其余图层补齐 `enabled`、`config`、`isCollapsed` 默认值。单条坏数据不得导致整个工作区恢复失败或已打开会话清空。

#### Scenario: 非数组 files 不导致崩溃

- **WHEN** 持久化会话中的 `files` 不是数组
- **THEN** 恢复流程按空会话处理
- **AND** 应用进入空工作区状态，不抛出未捕获异常

#### Scenario: 单个坏图层不影响其他图层

- **WHEN** 某个文件的图层列表包含 `null` 或缺少 `type` 的图层
- **THEN** 仅该非法图层被丢弃
- **AND** 文件与其他合法图层正常恢复

#### Scenario: 恢复图层补齐 config

- **WHEN** 持久化图层缺少 `config` 字段
- **THEN** 恢复后该图层的 `config` 为 `{}`
- **AND** 选中该图层时配置表单正常渲染，不崩溃
