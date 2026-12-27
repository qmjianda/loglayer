# search-query-correctness Specification

## Purpose

保证搜索输入语义与实际检索一致：正则参数正确传给 ripgrep，普通字面查询不被隐式改写，计数与定位反映真实匹配。

## Requirements

### Requirement: 正则搜索参数与错误反馈

系统 SHALL 将正则、大小写、整词配置以 ripgrep 可正确解析的参数顺序传递；当 ripgrep 以非 0/1 退出时 SHALL 将错误上报，不得静默返回空匹配。

#### Scenario: 不区分大小写正则

- **WHEN** 用户开启正则且未开启区分大小写，搜索 `Line (0|999990) MATCH`
- **THEN** 返回两条匹配，与直接执行等价 rg 的结果一致

#### Scenario: 正则与整词/大小写组合

- **WHEN** 用户组合开启正则、区分大小写、整词
- **THEN** 匹配集与直接执行等价 rg 的结果一致

#### Scenario: rg 参数错误可见

- **WHEN** 搜索参数导致 rg 以错误码退出
- **THEN** 搜索请求返回错误，而不是显示“无结果”

### Requirement: 字面查询保持原文

系统 SHALL 默认将搜索输入作为原文（或用户显式开启的正则）检索；包含 `=`、`AND`、`OR`、`NOT`、`LIKE` 等词元的普通查询不得被静默改写。

#### Scenario: 等号字面查询

- **WHEN** 文件包含 `status = 500 request failed`，用户未开启正则搜索 `status = 500`
- **THEN** 命中该行

#### Scenario: 布尔词字面查询

- **WHEN** 文件包含 `A AND B` 文本，用户搜索 `A AND B`
- **THEN** 命中该行，不转换为正则

### Requirement: 匹配计数与首条定位

系统 SHALL 以 1 基显示当前匹配序号；没有当前匹配时显示 0/N。搜索完成后 SHALL 自动定位首条匹配，不得依赖可能过期的 matchCount。

#### Scenario: 点击第 10 条结果

- **WHEN** 用户点击搜索结果第 10 条
- **THEN** 计数显示 `10 / N`

#### Scenario: 无当前匹配

- **WHEN** 搜索刚完成但尚未导航
- **THEN** 定位首条匹配并显示 `1 / N`

#### Scenario: 高亮行后新搜索

- **WHEN** 用户先点击某行再发起新搜索
- **THEN** 定位距离该行最近的下一条匹配

### Requirement: 所有 ripgrep 调用统一构造与错误上报

系统 SHALL 以统一方式构造所有 ripgrep 调用：选项位于模式之前，模式始终通过 `-e <pattern>` 显式传入，目标通过 `--` 分隔；字面查询即使以 `-` 开头也 MUST 按原文检索。任一 rg 进程以非 0/1 退出时 SHALL 上报可读错误，不得静默返回空结果。

#### Scenario: 单文件字面查询以连字符开头

- **WHEN** 文件包含 `-ERROR prefixed` 与 `ERROR plain`
- **AND** 用户以非正则模式搜索 `-ERROR`
- **THEN** 只命中包含 `-ERROR prefixed` 的行
- **AND** 不把 `-ERROR` 解析为 ripgrep 选项

#### Scenario: 过滤与统计查询以连字符开头

- **WHEN** 用户创建搜索词为 `-ERROR` 的过滤图层或触发相关统计
- **THEN** 过滤结果与统计计数只包含字面 `-ERROR` 的行
- **AND** 不出现参数解析错误或被吞掉的空结果

#### Scenario: 非法规格表达式错误可见

- **WHEN** 过滤图层或工作区搜索以正则模式提交 `[`
- **THEN** 对应的搜索/管线请求返回错误信息
- **AND** 前端或调用方能够展示该错误，而不是显示“没有匹配”

#### Scenario: 管线进程错误不静默

- **WHEN** 过滤管线中的 ripgrep 以非 0/1 退出
- **THEN** 管线通过错误通道上报该失败
- **AND** 不回退成“全部可见”或“空结果”而不提示

### Requirement: 整词正则匹配必须支持同起点替代分支回退

正则 + 整词模式下，若正则引擎在起始位置选中的左优先分支因后/前词边界不满足（前后为 Unicode 字母数字或 `_`）而无效，系统 MUST 尝试同一位置其它可行替代分支（例如 `foo|foobar` 在文本 `foobar` 必须匹配 `foobar`），不得因 `find_iter` 已推进而漏匹配；搜索、FILTER、HIGHLIGHT/ROWTINT 渲染与 TRANSFORM 替换 MUST 使用一致的整词边界语义（匹配前后非词字符或行首尾）。整词 + 正则可以保留捕获组引用并正确替换。

#### Scenario: 搜索/FILTER 匹配更长替代分支

- **WHEN** 以 `regex=true, wholeWord=true, caseSensitive=true` 匹配 `foo|foobar`
- **THEN** 文本 `foobar` 与 `foo` 匹配，`foobarbaz` 不匹配
- **AND** CJK 模式 `错误|错误码` 匹配 `错误码` 但不匹配 `错误码表`

#### Scenario: HIGHLIGHT 渲染覆盖更长分支

- **WHEN** HIGHLIGHT 图层配置 `query="foo|foobar", regex=true, wholeWord=true` 渲染行 `foobar`
- **THEN** 产生且仅产生覆盖 `0..6` 的高亮段

#### Scenario: TRANSFORM 替换更长分支与捕获组

- **WHEN** TRANSFORM 配置 `find="foo|foobar", replace="X", regex=true, wholeWord=true` 作用于 `foobar`
- **THEN** 替换结果为 `X`
- **AND** `find="id=(\d+)", replace="uid=$1", regex=true, wholeWord=true` 对 `id=42 ok` 仍替换为 `uid=42 ok`

### Requirement: CRLF 物理行匹配前移除行尾 CR

系统 SHALL 在所有物理行匹配与行内容输出路径中，与显示/导出保持同一行内容语义：对按 `\n`（或 UTF-16 码元换行）切分后残留在行尾的 CR（单字节编码 `\r`、UTF-16 LE `\r\0`、UTF-16 BE `\0\r`）MUST 在匹配、过滤、统计与返回内容前移除。正则 `$` 锚定不得被行尾 CR 阻断，行尾 CR 不得作为可匹配的行内容；单文件搜索、FILTER/TRANSFORM 后置过滤、图层统计与工作区搜索 MUST 结果一致。

#### Scenario: CRLF 日志正则锚定命中

- **WHEN** 文件行以 CRLF 结尾（内容含 `ERROR alpha`），用户以正则 `ERROR alpha$` 或 FILTER 图层正则 `^ERROR alpha$` 检索
- **THEN** 单文件搜索与 FILTER 均命中该行，匹配计数与行内高亮一致
- **AND** 以 `\r` 作为字面量或正则查询时不命中任何 CRLF 行

#### Scenario: UTF-16 CRLF 同样移除行尾 CR 码元

- **WHEN** UTF-16 LE/BE 日志以 CRLF 分行，用户以正则 `ERROR alpha$` 搜索
- **THEN** 匹配该行，行内容不包含行尾 CR

#### Scenario: 工作区搜索与统计遵循同一行内容语义

- **WHEN** 工作区日志以 CRLF 分行，用户以正则 `^ERROR timeout$` 或字面量 `timeout` 搜索工作区，或计算 HIGHLIGHT/FILTER 图层统计
- **THEN** 工作区搜索命中该行且返回的 `content` 不包含行尾 `\r`
- **AND** 图层统计计数与单文件搜索/FILTER 一致
