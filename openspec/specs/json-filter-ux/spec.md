# json-filter-ux Specification

## Purpose
TBD - created by archiving change improve-json-filter-ux. Update Purpose after archive.

## Requirements

### Requirement: JSON Lines 范围标识

JSON 字段过滤与高亮图层的显示名称、描述、帮助页与 README SHALL 明确其作用范围为 JSON Lines（每行一个完整 JSON 对象），不得暗示支持多行格式化 JSON 文档。

#### Scenario: 图层名称与描述限定 JSON Lines

- **WHEN** 用户打开添加图层菜单或查看帮助页
- **THEN** JSON 字段过滤/高亮图层名称与描述标明 JSON Lines 范围
- **AND** 文档说明多行格式化 JSON 不受支持

### Requirement: 非 JSON Lines 文件警告

选中 `JSON_FIELD` 或 `JSON_FIELD_HIGHLIGHT` 图层且当前文件 `jsonLines` 不为 `true` 时，配置区 SHALL 显示明确警告，说明多行格式化 JSON / 非 JSON 行不会被匹配，并给出转换为 JSONL 的示例命令；`jsonLines=true` 文件不得显示该警告。

#### Scenario: 非 JSON Lines 文件选中 JSON 过滤图层

- **WHEN** 用户打开多行格式化 JSON 或纯文本文件（`jsonLines=false`）并选中 JSON 字段过滤图层
- **THEN** 配置区显示“当前文件不是 JSON Lines 格式”警告
- **AND** 警告包含转换示例（`jq -c . input.json > output.jsonl`）
- **AND** 不改变图层配置与实际过滤行为

#### Scenario: JSON Lines 文件不显示格式警告

- **WHEN** 文件 `jsonLines=true` 且选中 JSON 字段过滤或高亮图层
- **THEN** 配置区不显示该格式警告

### Requirement: 稳定可调整的配置区

右侧操作台配置/摘要区 SHALL 使用稳定高度区域，点击/切换图层不改变其高度；用户 SHALL 能通过鼠标拖拽或键盘方向键调整高度、双击复位，高度持久化且脏数据回退默认值。区域高度 MUST clamp 在最小/最大值之间。

#### Scenario: 拖拽与键盘调整高度

- **WHEN** 用户拖拽配置区底部分隔条或按方向键
- **THEN** 配置区高度在最小/最大值内变化且下方内容不被挤压跳变
- **AND** 分隔条具备 `separator` 语义与 `aria-valuenow/min/max`
- **AND** 新高度写入 localStorage

#### Scenario: 双击复位与脏数据回退

- **WHEN** 用户双击分隔条
- **THEN** 配置区高度恢复默认值
- **WHEN** localStorage 中的高度为非法 JSON、非数字、缺失字段或越界值
- **THEN** 回退/收敛到合法默认范围且不抛异常

#### Scenario: 切换图层不改变高度

- **WHEN** 用户在未选中图层（文件摘要）与选中不同配置高度的图层之间切换
- **THEN** 配置区高度保持不变，仅内部内容滚动/替换

### Requirement: JSON 字段表单紧凑布局

`JSON_FIELD` / `JSON_FIELD_HIGHLIGHT` 配置表单 SHALL 在运算符为 `exists` 时隐藏匹配值输入；其他运算符时字段路径整行、运算符与匹配值同行，保持现有字段标签与可访问名称。

#### Scenario: exists 隐藏匹配值

- **WHEN** 运算符选择“存在”
- **THEN** 不渲染匹配值输入框
- **WHEN** 运算符切换为“等于”或其他需要值的运算符
- **THEN** 重新显示匹配值输入框且保留可访问标签“匹配值”
