# Spec Delta

## ADDED Requirements

### Requirement: 命令面板默认选中可用命令

命令面板过滤结果变化或初始打开时，选中索引 SHALL 指向可用命令：若当前有界索引对应 `enabled === false` 的命令，MUST 自动落到首个可用命令索引；结果中没有任何可用命令时保持有界索引且不执行任何命令。用户直接按 Enter MUST 执行当前高亮的可用命令，禁用命令 MUST NOT 被高亮为选中项或被键盘执行。

#### Scenario: 首个匹配命令被禁用

- **WHEN** 过滤结果第一项 `enabled` 为 false 且第二项为可用命令
- **THEN** 第二项带 `aria-selected="true"`，第一项不被高亮
- **AND** 此时按 Enter 执行第二项命令，第一项禁用命令不执行

#### Scenario: 过滤变化导致原选中项变禁用

- **WHEN** 用户选中某索引后修改搜索词，使新过滤结果同一索引对应禁用命令
- **THEN** 选中索引自动移动到首个可用命令

#### Scenario: 全部命令禁用

- **WHEN** 过滤结果全部为禁用命令
- **THEN** 选中索引保持在有效范围内，按 Enter 不执行任何命令
