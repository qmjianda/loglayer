# Spec Delta

## ADDED Requirements

### Requirement: 编码支持说明与实现一致

README 与帮助页描述编码行为时 MUST 反映实际支持范围：自动检测常见编码（UTF-8、UTF-16、GBK、GB18030 等）、状态栏可手动切换编码；不得继续声称仅支持 UTF-8 或编码切换不可用。

#### Scenario: 英文 README 编码说明更新

- **WHEN** 读者查看英文 README 的已知限制或功能说明
- **THEN** 不再出现“decodes text as UTF-8”/“non-UTF-8 logs may contain replacement characters”的过期限制表述
- **AND** 说明支持自动检测与状态栏手动切换编码

#### Scenario: 中文 README 与帮助页一致

- **WHEN** 读者查看中文 README 或帮助页的编码说明
- **THEN** 不再声明“当前读取/搜索链路按 UTF-8 解码”或“仅支持 UTF-8”
- **AND** 说明可在状态栏切换编码
