# search-query-correctness

## ADDED Requirements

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
