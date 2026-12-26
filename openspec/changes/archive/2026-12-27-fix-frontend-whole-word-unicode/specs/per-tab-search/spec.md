# Spec Delta

## ADDED Requirements

### Requirement: 前端整词匹配使用与后端一致的 Unicode 词边界

前端渲染器（HIGHLIGHT、ROWTINT、LEVEL、即时搜索高亮）在 `wholeWord` 模式下 MUST 将 Unicode 字母/数字/`_` 视为词字符；CJK 表意文字相邻不构成边界，全角标点等非词字符构成边界，且匹配区间仅覆盖匹配文本本身。环境不支持 Unicode 属性转义时 MUST 降级而不抛错。

#### Scenario: 中文词内不误高亮

- **WHEN** 前端 `renderWithIsolation('HIGHLIGHT', '发生ERROR报错', { query: 'ERROR', wholeWord: true })` 或 `LEVEL` 渲染 `错误ERROR报错`
- **THEN** 不产生高亮段，`ROWTINT` 不产生行样式

#### Scenario: 全角标点构成边界

- **WHEN** 前端对 `，ERROR！` 执行整词 `ERROR` 的 HIGHLIGHT 或 LEVEL 渲染
- **THEN** 仅产生覆盖 `ERROR` 自身的段（`[1,6]`），不包含全角标点
