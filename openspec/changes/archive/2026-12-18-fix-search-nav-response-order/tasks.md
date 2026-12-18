# Tasks

## 1. 验收测试（先红）

- [x] 1.1 连续 findNextSearchMatch 乱序返回仅应用最新结果（旧响应返回 -1，不覆盖 rank/index）。
- [x] 1.2 等待期间 setQuery 新词后旧导航结果被丢弃且不调用 index 接口。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 引入 searchNavSeqRef 与 query/config 上下文 ref，覆盖 findNextSearchMatch/jumpToRank。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-nav-response-order --strict` 通过并归档。
