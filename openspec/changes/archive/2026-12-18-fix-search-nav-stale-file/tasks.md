# Tasks

## 1. 验收测试（先红）

- [x] 1.1 findNextSearchMatch 等待 nearest 期间切换文件/面板返回 -1 且不请求 index/不写 rank（修复前失败 → 红）。
- [x] 1.2 jumpToRank 等待 index 期间切换文件返回 -1 且不写面板 rank（修复前失败 → 红）。

## 2. 实现

- [x] 2.1 useSearch 增加最新 file/panel ref，两个导航函数 await 后校验并丢弃过期结果。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-nav-stale-file --strict` 通过并归档。
