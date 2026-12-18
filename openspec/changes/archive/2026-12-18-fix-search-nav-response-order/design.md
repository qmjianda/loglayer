# Design

## Context

PR #84 用 activeFileId/activePanelId ref 丢弃跨文件/面板的迟到响应，但同一文件/面板内：连续 F3 请求乱序、导航等待期间 query/config 变化未被识别。

## Decisions

- 每次 `findNextSearchMatch`/`jumpToRank` 在入口捕获 requestFileId/requestPanelId/requestQuery/searchConfigKey 并递增 `searchNavSeqRef`；所有 await 返回后检查 refs 与序号，任一不一致返回 -1、不调用后续后端接口、不写 currentMatch。
- 搜索上下文 key 复用单行模板 `${regex}${caseSensitive}${wholeWord}${mode}`，与 SearchResultsPanel 一致，避免多行字面量影响 V8 行覆盖。
- 卸载 cleanup 递增序号，确保未完成导航不会在卸载后写 store。
- 保留 PR #84 的跨文件/面板丢弃与正常同查询导航语义。

## Risks

- 低风险：仅在请求被更新导航/查询条件取代或卸载时丢弃；同条件单次导航不变。
