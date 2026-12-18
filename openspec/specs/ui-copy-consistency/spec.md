# ui-copy-consistency Specification

## Purpose
TBD - created by archiving change fix-ui-chinese-copy. Update Purpose after archive.

## Requirements

### Requirement: 用户可见文案中文化一致

中文界面中的错误、加载、未知类型、通用按钮与右键菜单操作项 SHALL 使用中文文案，MUST NOT 残留英文占位文案；错误恢复与通用按钮 SHALL 具备明确 `type="button"` 与可点击光标样式。

#### Scenario: 根错误边界空消息

- **WHEN** 渲染错误边界捕获到消息为空的异常
- **THEN** 显示“未知错误”与“重试”按钮
- **AND** 重试按钮为 `type="button"` 且带 `cursor-pointer`

#### Scenario: 日志加载态

- **WHEN** 非空日志文件尚在加载且未测量出视口
- **THEN** 显示“正在加载日志行...”，不显示英文“Loading lines...”

#### Scenario: 未知动态字段类型

- **WHEN** 动态表单收到不支持的字段类型 `unknown`
- **THEN** 显示“未知字段类型：unknown”

#### Scenario: 通用按钮加载态

- **WHEN** 通用 Button 处于 `isLoading`
- **THEN** 按钮禁用并显示“加载中...”，普通按钮具备 `cursor-pointer`

#### Scenario: 右键菜单

- **WHEN** 打开日志右键菜单
- **THEN** 操作项显示“复制 / 添加高亮 / 添加过滤 / 添加书签”，已书签行显示“移除书签”

### Requirement: 路径选择器图标使用矢量组件而非 emoji/字符

`RemotePathPicker` 的错误态 SHALL 使用矢量图标组件（如 lucide `AlertCircle` 并标注 `aria-hidden`）加纯错误文本，MUST NOT 在错误文案前拼接 `⚠️` emoji；关闭按钮 SHALL 使用矢量图标组件（如 `X`）并保留可访问名称 `关闭` 与 `type="button"`，MUST NOT 使用 `✕` 等字符充当图标。

#### Scenario: 错误态显示矢量图标与纯错误文案

- **WHEN** `listDirectory` 抛出错误（如“目录加载失败”）
- **THEN** 错误区域渲染 `svg` 图标与文本“目录加载失败”
- **AND** 页面中不出现 `⚠️` emoji 字符

#### Scenario: 关闭按钮使用 X 图标与可访问名称

- **WHEN** 用户查看或使用路径选择器关闭按钮
- **THEN** 按钮包含 `svg` 图标、可访问名称为“关闭”、`type="button"` 且无字符文本 `✕`
