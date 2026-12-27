# structured-json-logs Specification

## Purpose
让 LogLayer 识别 JSON Lines 日志、支持按字段过滤，并在不牺牲大文件虚拟滚动性能的前提下对可见行做结构化渲染；纯文本日志保持既有行为。

## Requirements

### Requirement: JSON Lines 自动识别

系统 SHALL 在打开文件时按会话编码解码并采样前 200 个非空行，当其中至少 80% 可解析为顶层 JSON 对象（`dict`）时判定为 JSON Lines，并在文件加载信号、文件信息接口与前端文件模型中提供 `jsonLines` 布尔值及采样得到的字段路径列表 `jsonFieldPaths`（只含路径，不含字段值）。纯文本日志、非法 JSON 与非对象 JSON 行不得触发结构化模式。

#### Scenario: JSON 对象行达到阈值

- **WHEN** 打开一个前 200 个非空行中至少 80% 是 JSON 对象的日志文件
- **THEN** 文件元数据中 `jsonLines` 为 `true`
- **AND** `jsonFieldPaths` 包含 `level`、`message`、`context.user.id` 等采样字段路径，且限制数量与深度

#### Scenario: 纯文本或非对象 JSON 文件

- **WHEN** 打开纯文本日志，或打开主要由 JSON 数组/标量/非法 JSON 组成的文件
- **THEN** `jsonLines` 为 `false`
- **AND** `jsonFieldPaths` 为空
- **AND** 既有查看、搜索与过滤行为不变

#### Scenario: 非 UTF-8 文件解码后检测

- **WHEN** 打开 GBK 或 UTF-16 编码的 JSON Lines 日志
- **THEN** 采样在会话编码解码后的文本上进行
- **AND** 检测结果与相同内容的 UTF-8 文件一致

### Requirement: JSON 字段过滤图层

系统 SHALL 提供 FILTERING 类别的 JSON 字段过滤图层，按点路径（支持嵌套与数组下标）读取 JSON 对象字段并支持 `equals`、`contains`、`regex`、`exists`、`gt`、`lt` 运算符；字段缺失、类型不符、非法 JSON 行与非 JSON 行 MUST 视为不匹配。该图层 SHALL 经现有图层注册与管线执行，配置可随工作区/预设持久化，移除后恢复过滤前视图。

#### Scenario: 按嵌套字段过滤

- **WHEN** 添加字段为 `context.user.id`、运算符为 `equals`、值为 `42` 的 JSON 字段过滤图层
- **THEN** 仅保留该路径等于 `42` 的行
- **AND** 数组下标路径（如 `items.0.id`）行为一致

#### Scenario: 运算符语义

- **WHEN** 分别使用 `contains`、`regex`、`exists`、`gt`、`lt`
- **THEN** 按对应语义匹配，数值比较仅作用于数值字段
- **AND** `ignoreCase` 仅影响字符串相等/包含匹配

#### Scenario: 非 JSON 行与非法行不匹配

- **WHEN** 文件混有普通文本行、非法 JSON 行或缺少目标字段的 JSON 行
- **THEN** 这些行不会出现在字段过滤结果中
- **AND** 不因单行解析失败中断管线或影响其他行

#### Scenario: 编码文件过滤一致

- **WHEN** 对 GBK/UTF-16 编码的 JSON Lines 文件执行字段过滤
- **THEN** 结果与内容相同的 UTF-8 文件一致

#### Scenario: 持久化与移除

- **WHEN** 将字段过滤图层保存到工作区或预设并重新加载
- **THEN** 恢复相同配置与过滤结果
- **WHEN** 移除该图层
- **THEN** 视图恢复为未过滤状态

### Requirement: 结构化渲染

系统 SHALL 在前端渲染层对 JSON Lines 的可见行做结构化渲染，区分 JSON 的 key 与 value（如高亮/着色），并保持非 JSON 行与既有文本渲染一致。解析与渲染 MUST 仅针对当前可见行，复用渲染错误隔离与有界缓存；单行解析或渲染失败不得影响其他行或其他渲染图层。

#### Scenario: 可见行结构化渲染

- **WHEN** 打开 JSON Lines 文件并滚动查看
- **THEN** 当前可见的 JSON 行按 key/value 分段渲染
- **AND** 非 JSON 行、非法 JSON 行按原文本渲染

#### Scenario: 仅处理可见行与错误隔离

- **WHEN** 打开十万行以上的 JSON Lines 文件
- **THEN** 浏览器只解析当前可见行（及少量缓冲行），不因总行数增长而全量解析
- **AND** 单个渲染器异常或某行 JSON 解析失败时该行正常显示，其他行与图层不受影响

### Requirement: 字段入口与文档

系统 SHALL 在界面中展示采样得到的 JSON 字段路径列表，用户点击字段即可生成预填的字段过滤图层配置；纯文本文件不展示可用字段。README 与帮助页 SHALL 说明 JSON Lines 支持范围与非目标。

#### Scenario: 点击字段生成过滤配置

- **WHEN** 用户打开 JSON Lines 文件并从字段列表选择 `level`
- **THEN** 系统打开/添加预填字段 `level` 的 JSON 字段过滤图层配置
- **AND** 用户确认后由后端执行过滤

#### Scenario: 文档一致

- **WHEN** 用户查阅 README 或帮助页
- **THEN** 能看到 JSON Lines 的自动识别、字段过滤与限制说明
- **AND** 与实现能力一致

### Requirement: JSON 字段数值比较阈值必须为有限数值

`JSON_FIELD` 过滤与 `JSON_FIELD_HIGHLIGHT` 高亮在执行 `gt`/`lt` 或数值 `equals` 时，MUST 将阈值文本解析为有限浮点数；解析失败、`NaN`、`±Infinity` 或溢出为无穷大的科学计数法（如 `1e999`）MUST 视为无效配置：过滤图层不激活（保留全部行、不得隐藏或误匹配任何行），高亮不产出样式。两入口 MUST 使用同一有限数值判定语义。

#### Scenario: 非有限阈值不产生过滤或高亮

- **WHEN** 日志为 `{"v":1}`、`{"v":2}`、普通文本行与 `{"v":"x"}`，图层为 `JSON_FIELD{field:"v", operator:"lt", value:"1e999"}`（或 `gt`）
- **THEN** 过滤结果保留全部行（配置无效按 no-op 处理）
- **AND** 同一配置的 `JSON_FIELD_HIGHLIGHT` 不对任意行着色

#### Scenario: 合法有限阈值保持比较语义

- **WHEN** 阈值分别为 `1`、`1.5`、`1e2` 等有限数值
- **THEN** `gt`/`lt`/数值 `equals` 与既有比较结果一致
