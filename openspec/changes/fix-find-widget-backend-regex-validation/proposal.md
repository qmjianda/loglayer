# Proposal

## Why

`regex-validation-engine` 明确按执行引擎校验正则：后端 Rust 引擎执行的正则（FILTER/TRANSFORM/JSON_FIELD 等）遇到 `(?i)`、`(?P<name>...)` 等非 JS 构造不得误报“正则表达式无效”。

但 `EditorFindWidget`（单文件搜索，实际由 Rust `LineMatcher` 编译执行）仍用手写 `new RegExp(query)` 即时校验：用户输入后端可正确匹配的 `(?i)error` 或 `(?P<word>ERROR)` 时，JS 构造抛错导致组件显示“正则无效”红框并隐藏真实匹配计数，误导用户；真正后端支持的匹配结果已正常返回却无法看到 `当前/总数`。

先红：`EditorFindWidget.test.tsx` 新增后端合法正则用例；初始对 `(?i)error` 渲染出“正则无效”（期望不显示并显示 `1 / 3`）。

## What Changes

- `utils/layerValidation.ts` 导出 `isBackendRegexInvalid(pattern)`，复用已有 `regexInvalid(pattern, false)` 后端宽松校验（识别 `(?i)`/`(?P<` 等非 JS 合法构造，普通非法表达式仍判定无效）。
- `EditorFindWidget` 的 `isRegexInvalid` 改用该函数，保持搜索中/无结果/正则无效展示逻辑与既有 `[` 非法表达式测试不变。
- 新增前端组件测试覆盖 `(?i)error` 与 `(?P<word>ERROR)` 不显示正则无效且正常显示匹配计数。

## Capabilities

### Modified Capabilities

- `regex-validation-engine`：查找框即时正则校验与后端 Rust 执行引擎对齐，非 JS 但 Rust 合法的构造不误报无效。

## Impact

- 前端：`frontend/src/components/EditorFindWidget.tsx`、`frontend/src/utils/layerValidation.ts` 及测试
- 无协议/Rust 变化、不改版本号。
