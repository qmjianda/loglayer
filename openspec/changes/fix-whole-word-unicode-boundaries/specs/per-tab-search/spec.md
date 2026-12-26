# Spec Delta

## ADDED Requirements

### Requirement: 整词匹配在各路径与编码下使用统一 Unicode 词边界

整词匹配（`wholeWord`）在 FILTER 过滤、单文件搜索、工作区搜索、行内 HIGHLIGHT/ROWTINT/LEVEL 渲染及多编码解码中 MUST 使用同一词字符定义（Unicode 字母数字与 `_`）；全角/中文标点等非词字符构成边界，CJK 表意文字与 ASCII 字母数字/下划线相邻不构成边界。对 GBK/Big5/Shift_JIS/UTF-16 等编码，整词与 ASCII 查询 MUST 基于解码后的字符判断，不得把多字节尾字节或高字节误当词字符或匹配位置。

#### Scenario: UTF-8 中文与全角标点边界

- **WHEN** UTF-8 文件包含 `发生ERROR报错`、`，ERROR！`、`ERROR_CODE`、`ERROR plain`，以整词搜索 `ERROR`
- **THEN** 单文件搜索、工作区搜索与 FILTER 图层结果均为仅 `，ERROR！` 与 `ERROR plain` 两行
- **AND** 行内高亮仅标记这两行的 `ERROR`

#### Scenario: 渲染整词与搜索一致

- **WHEN** 对 `发生ERROR报错` 与 `，ERROR！` 应用整词 `ERROR` 的 HIGHLIGHT 或 LEVEL 渲染
- **THEN** 前者不产生高亮段，后者产生覆盖 `ERROR` 本身的段

#### Scenario: 非 UTF-8 编码整词解码后匹配

- **WHEN** 打开 GBK 编码文件，内容为 `，ERROR！` 与 `ERROR_CODE` 两行，以整词搜索 `ERROR`
- **THEN** 仅第一行命中（全角标点边界，第二行下划线非边界）
