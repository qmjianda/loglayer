# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `registry.test.ts` 宽松正则本地高亮 5 例（`(?i)`、`(?-i)`、`(?P<name>)`、ROWTINT+wholeWord、非法降级）先红。
- [x] 1.2 新增 `LogRow.test.tsx` 搜索高亮 2 例、`SearchResultsPanel.test.tsx` 结果行高亮 1 例、`ruleEngine.test.ts` 1 例、`jsonFieldHighlightRenderer.test.ts` 1 例先红。
- [x] 1.3 `layerValidation.test.ts` 渲染层宽松语法期待不误报、`(?i)[` 期待无效，先红。

## 2. 实现

- [x] 2.1 新增共享 `frontend/src/utils/regexCompat.ts::translateRustRegex`/`isRustOnlyFlagSyntax`。
- [x] 2.2 `registry.buildMatcher`、`ruleEngine.buildMatcher`、`jsonHighlightRenderer` 接入转换层（保留错误隔离降级）。
- [x] 2.3 `layerValidation.regexInvalid` 接入转换层，避免宽松前缀短路校验。

## 3. 验证

- [x] 3.1 目标测试全绿；`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate fix-relaxed-regex-highlight --strict` 通过并归档。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
