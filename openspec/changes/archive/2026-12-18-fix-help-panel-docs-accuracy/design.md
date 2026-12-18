# Design

## Context

README 已包含 TRACE 等级与访问控制完整说明，但内置 HelpPanel 是用户无需离开应用即可查看的文档入口，仍保留迁移前旧文案：缺 TRACE、声称可切换自动换行、并明确写“没有用户认证”。这些描述分别与 LEVEL 渲染/统计、SettingsPanel 禁用状态、CLI `AccessPolicy` 实现冲突。

## Decisions

- 仅修正 HelpPanel 文案与测试，不改变任何运行时行为。
- 访问控制文案保持简洁并给出三个关键 CLI 开关与自动令牌提示，细节由 README 承载；不复制冗长的安全实现段落。
- 自动换行说明直接标注“虚拟滚动下自动换行暂不可用”，与实际 SettingPanel 提示一致。
- 测试使用容器 `textContent` 断言关键片段：包含完整六等级列表、包含 `--token`/`--read-only`/`--allowed-root`、不包含“当前版本没有用户认证”、包含自动换行不可用说明，避免脆弱 DOM 层级选择器。

## Risks

- 低风险：纯文档文案与测试；不涉及构建/运行时逻辑，tsc/lint/build/相关测试与 E2E 覆盖验证。
