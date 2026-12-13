# right-inspector-panel Specification (Delta)

## ADDED Requirements

### Requirement: 图层预设持久化容错

系统 SHALL 在从 localStorage 加载图层预设时校验数据结构：非数组数据回退为空列表并使用默认预设；缺少有效 `id`/`name`/`layers` 的条目被丢弃；`layers` 中的非法图层被过滤并补齐 `enabled`/`config` 默认值。坏数据不得导致应用崩溃或阻止合法预设加载。

#### Scenario: 非数组预设数据回退默认预设

- **WHEN** `loglayer_presets` 中存储的是对象、字符串或 `null` 而非数组
- **THEN** 应用正常启动并显示系统默认预设
- **AND** 不出现未捕获异常或整页空白

#### Scenario: 丢弃结构不完整的预设

- **WHEN** 预设数组中包含缺少 `layers` 的条目
- **THEN** 该条目不出现在预设列表中
- **AND** 同一数组中的合法预设仍可正常加载与应用

#### Scenario: 过滤预设中的非法图层

- **WHEN** 合法预设的 `layers` 数组包含 `null` 或缺少 `type` 的条目
- **THEN** 这些非法图层被过滤
- **AND** 该预设中的合法图层仍保留并可应用
