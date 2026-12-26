# Proposal

## Why

后端整词语义已统一为 Unicode 词字符（字母/数字/`_`，见 `fix-whole-word-unicode-boundaries`），但前端渲染器注册表仍使用 ASCII 词边界：

1. `frontend/src/rendering/registry.ts::buildMatcher` 对 `wholeWord` 使用 `[^\w]`（JS `\w` 仅 ASCII）包裹匹配；`HIGHLIGHT`/`ROWTINT` 在回退渲染与 `LogRow` 即时搜索高亮中把 `发生ERROR报错` 里的 `ERROR` 误判为整词，与后端搜索/过滤结果不一致（违反 `per-tab-search`「搜索/计数/高亮使用同一配置结果一致」）。
2. `getLevelMatcher` 使用 `\b${level}\b`（JS `\b` 仅 ASCII），`LEVEL` 渲染器在 `错误ERROR报错` 中误高亮 `ERROR`，而在 `，ERROR！` 中行为不一致。

先红：新增前端测试 `registry.test.ts` 的 `wholeWord 使用 Unicode 词字符边界（与后端一致）` 与 `LEVEL 整词边界遵循 Unicode 词字符`，初始失败：`发生ERROR报错` 与 `错误ERROR报错` 均产生高亮段。

## What Changes

- `buildMatcher` 在 `wholeWord` 时改用 Unicode 属性转义前后瞻 `(?<![\p{L}\p{N}_])(...)(?![\p{L}\p{N}_])`（追加 `u` 标志；不支持/非法时回退旧 ASCII 包裹），不吞前导分隔符，`matchedSpan` 仍取 group 1。
- `getLevelMatcher` 改为同样的 Unicode 整词前后瞻（`giu`，异常回退 `\b`）。
- 前端测试覆盖 HIGHLIGHT/ROWTINT/LEVEL 对中文词内、全角标点边界的行为。

## Capabilities

### Modified Capabilities

- `per-tab-search`：前端搜索高亮、回退 HIGHLIGHT/ROWTINT/LEVEL 渲染器与后端使用同一 Unicode 词边界语义。

## Impact

- 前端：`frontend/src/rendering/registry.ts`、`frontend/src/rendering/registry.test.ts`
- 后端/协议无变化、不改版本号。
