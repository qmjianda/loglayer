# Spec Delta

## ADDED Requirements

### Requirement: 路径选择器图标使用矢量组件而非 emoji/字符

`RemotePathPicker` 的错误态 SHALL 使用矢量图标组件（如 lucide `AlertCircle` 并标注 `aria-hidden`）加纯错误文本，MUST NOT 在错误文案前拼接 `⚠️` emoji；关闭按钮 SHALL 使用矢量图标组件（如 `X`）并保留可访问名称 `关闭` 与 `type="button"`，MUST NOT 使用 `✕` 等字符充当图标。

#### Scenario: 错误态显示矢量图标与纯错误文案

- **WHEN** `listDirectory` 抛出错误（如“目录加载失败”）
- **THEN** 错误区域渲染 `svg` 图标与文本“目录加载失败”
- **AND** 页面中不出现 `⚠️` emoji 字符

#### Scenario: 关闭按钮使用 X 图标与可访问名称

- **WHEN** 用户查看或使用路径选择器关闭按钮
- **THEN** 按钮包含 `svg` 图标、可访问名称为“关闭”、`type="button"` 且无字符文本 `✕`
