# Proposal

## Why

后端 Rust 正则引擎支持 `(?i)`、`(?-i)`、`(?P<name>...)` 等宽松语法，搜索面板与查找框已按后端宽松规则校验（`regex-validation-engine`）。但前端本地高亮链路仍把用户表达式直接交给 JS `RegExp`：

- 正则搜索 `(?i)ERROR`、`(?P<word>ERROR)` 后端能找到命中并跳转，但 `LogRow` 搜索高亮与 `HighlightedText`（搜索结果/工作区结果）构造 `new RegExp` 抛错后被错误隔离吞掉，命中行没有任何高亮片段；
- `HIGHLIGHT`/`ROWTINT`/`JSON_FIELD_HIGHLIGHT` 图层校验把后端渲染引擎可执行的同类表达式误报为“正则表达式无效”，与搜索/过滤行为不一致；
- 宽松前缀还会让校验短路（`(?i)[` 被误判合法），掩盖其后的真实语法错误。

先红：`registry.test.ts`、`LogRow.test.tsx`、`SearchResultsPanel.test.tsx`、`ruleEngine.test.ts`、`jsonFieldHighlightRenderer.test.ts`、`layerValidation.test.ts` 共 10 条用例在旧实现上失败（无 segments/mark/高亮 span，或误报无效）。

## What Changes

- 新增共享 `frontend/src/utils/regexCompat.ts::translateRustRegex`：将起始全局内联标志 `(?i)`/`(?-i)`/`(?m)`/`(?s)` 合并进 JS flags（覆盖配置默认大小写策略）、与当前有效标志一致的内联/作用域标志退化移除、`(?P<name>...)` 转为 JS `(?<name>...)`；无法等价表示的构造（中段/作用域改标志、x/U/u/R 标志）返回 `null` 由调用方降级。
- `registry.buildMatcher`（HIGHLIGHT/ROWTINT/搜索高亮）、`ruleEngine.buildMatcher`、`jsonHighlightRenderer` 与 `layerValidation.regexInvalid` 统一接入转换层；转换后仍非法表达式继续报错，宽松构造不再短路校验。
- 更新 `regex-validation-engine` 规范：浏览器本地渲染层对可等价转换的宽松语法不再误报，并新增本地高亮等价语义要求。

## Capabilities

### Modified Capabilities

- `regex-validation-engine`：校验与本地高亮统一复用宽松语法转换；后端合法且可等价转换的构造在渲染层不再误报，非法表达式（含 `(?i)[`）继续提示。

## Impact

- 前端：`frontend/src/utils/regexCompat.ts`、`rendering/{registry,ruleEngine,jsonHighlightRenderer}.ts`、`utils/layerValidation.ts` 及对应测试。
- 无 Rust/协议/依赖/版本号变化。
