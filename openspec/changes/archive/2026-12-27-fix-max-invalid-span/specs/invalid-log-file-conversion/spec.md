# Spec Delta

## ADDED Requirements

### Requirement: 非法字节连续跨度统计

`TextInspection.maxInvalidSpan` MUST 表示完整校验中相邻非法字节/码元的最长连续跨度：相邻非法段（上一段结束偏移等于下一段起始偏移）累计长度；合法文本或 NUL 打断连续跨度；UTF-8 连续非法字节与 UTF-16 连续孤立代理均按字节跨度累计；流式分块扫描结果 MUST 与整段扫描一致。

#### Scenario: UTF-8 连续非法字节

- **WHEN** 文件内容含连续 3 个非法字节、后接合法文本、再含连续 4 个非法字节与末尾截断的 2 字节序列
- **THEN** `invalidBytes = 9`
- **AND** `maxInvalidSpan = 4`

#### Scenario: UTF-16 连续孤立代理

- **WHEN** UTF-16LE 文件含 3 个连续孤立高代理码元（每个 2 字节，彼此相邻）
- **THEN** `invalidBytes = 6`
- **AND** `maxInvalidSpan = 6`

#### Scenario: 合法内容与 NUL 打断跨度

- **WHEN** 两段非法字节之间夹有合法文本或 NUL 字符
- **THEN** 两段不累计为同一连续跨度
- **AND** `maxInvalidSpan` 取各段中的最大值
