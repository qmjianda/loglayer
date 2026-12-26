# Spec Delta

## ADDED Requirements

### Requirement: 工作区搜索非法正则返回可读中文错误语义

`search_workspace` 在 `regex=true` 且查询表达式无法编译时必须返回 `InvalidInput` 错误且 `message` 包含中文“搜索表达式无效”及原始解析细节，使前端错误态保留输入/配置并提供重试入口，而不是只显示底层英文 `regex parse error`。合法表达式、普通文本查询与其它错误（目录不存在等）行为保持不变。

#### Scenario: 非法正则表达式

- **WHEN** 用户开启正则并提交 `[`
- **THEN** `SearchWorkspace` 返回 `InvalidInput` 错误
- **AND** 错误消息包含“搜索表达式无效”语义与正则细节
- **AND** 前端工作区搜索面板显示错误文案与重试按钮，保留用户输入与配置

#### Scenario: 合法正则不受影响

- **WHEN** 用户以正则 `ERROR\\d+` 搜索工作区
- **THEN** 搜索正常返回文件分组匹配结果
