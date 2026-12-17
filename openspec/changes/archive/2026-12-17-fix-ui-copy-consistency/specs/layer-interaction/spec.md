# Spec Delta

## ADDED Requirements

### Requirement: 等级图层术语统一

系统 SHALL 在用户可见文案与新建图层默认名称中统一使用“等级”（与后端图层显示名“等级图层”一致）；新建 LEVEL 图层默认名 MUST 为“等级”，帮助文档与 README 中的过滤描述 MUST 使用“按等级过滤”，不得在同一功能中混用“级别/等级”。

#### Scenario: 新建等级图层名称

- **WHEN** 用户通过“添加图层”或预设以外入口新建 LEVEL 图层
- **THEN** 图层默认名称为“等级”，过滤条显示“等级：ERROR”等一致文案
- **AND** 历史已保存的“级别”图层名称保持不变

#### Scenario: 帮助文档术语一致

- **WHEN** 用户查看 HelpPanel 或 README
- **THEN** 等级过滤说明统一使用“等级”术语
- **AND** 不再出现“日志级别统计”过期说明
