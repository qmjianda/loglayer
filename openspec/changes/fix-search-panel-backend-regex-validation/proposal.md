# Proposal

## Why

`regex-validation-engine` 要求按执行引擎校验正则，后端 Rust 引擎执行的正则遇到 `(?i)`/`(?P<name>...)` 等非 JS 合法构造不得误报“正则表达式无效”。上一轮已修复 `EditorFindWidget`，但侧栏 `SearchPanel` 仍直接用 `new RegExp(inputValue)` 校验：

- 开启正则输入 `(?i)ERROR` / `(?P<word>ERROR)` 时，JS 构造抛错 → 输入框显示红框与“无效的正则表达式”，但下方后端搜索/结果正常出现，状态自相矛盾；
- 普通非法表达式如 `[` 仍需即时提示。

先红：`SearchPanel.test.tsx` 新增后端合法正则用例；初始 `(?i)ERROR` 渲染出“无效的正则表达式”（期望不显示）。

## What Changes

- `SearchPanel` 正则校验改用 `utils/layerValidation.ts::isBackendRegexInvalid`（与查找框、后端图层校验共用宽松规则）；普通非法表达式仍返回无效。
- 新增前端测试覆盖 `(?i)ERROR`、`(?P<word>ERROR)` 不误报与 `[` 仍显示无效提示；既有 Alt 快捷键/历史/查询语义测试保持通过。

## Capabilities

### Modified Capabilities

- `regex-validation-engine`：侧栏搜索框正则即时校验与后端 Rust 引擎对齐，非 JS 但 Rust 合法构造不误报无效。

## Impact

- 前端：`frontend/src/components/SearchPanel.tsx`、`frontend/src/components/SearchPanel.test.tsx`
- 无协议/Rust 变化、不改版本号。
