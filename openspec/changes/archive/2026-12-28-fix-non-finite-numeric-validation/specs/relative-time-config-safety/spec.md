# relative-time-config-safety Delta

## ADDED Requirements

### Requirement: 相对时间前端校验与后端一致拒绝非有限溢数值

`getLayerConfigIssues` 对 `RELATIVE_TIME_FILTER.value` 的校验 MUST 与后端配置解析一致：解析结果必须为有限正数，`1e999` 等溢出为非有限数的文本 MUST 返回「时间数值需为正数」提示，不得因十进制正则匹配而静默通过；后端对该配置保持 no-op（保留全部行）。

#### Scenario: 溢出数值前后端一致

- **WHEN** `RELATIVE_TIME_FILTER` 配置 `{unit:"hours", value:"1e999"}`
- **THEN** 前端校验返回「时间数值需为正数」
- **AND** 后端管线按无效配置保留全部日志行
