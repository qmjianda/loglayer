# Tasks

## 1. 复现（红）

- [x] 1.1 `DebugOverlay.test.tsx` 缓存全来源/容量摘要用例：旧实现缺 `level_stats` 行与容量摘要先红。
- [x] 1.2 `DebugOverlay.test.tsx` 全面板搜索状态用例：旧实现只显示 active 面板、缺少非活动面板先红。
- [x] 1.3 `DebugOverlay.test.tsx` 真实事件流用例：旧实现仅显示 `overlay opened` 占位先红。
- [x] 1.4 `DebugOverlay.test.tsx` 过期刷新响应/关闭后迟到响应/错误态恢复用例：旧实现乱序覆盖、重开显示陈旧快照、失败永久加载先红。
- [x] 1.5 `workspaceProjection.test.ts` 最近事件摘要/有界/忽略丢弃与进度事件用例：旧状态无 `recentEvents` 先红。

## 2. 实现

- [x] 2.1 `workspaceProjection` 增加 `ProjectedEvent`/`MAX_RECENT_EVENTS`/`summarizeRpcEvent`/`recentEvents`，在 `applyEvent` 通过校验后追加并在 `reset` 清空。
- [x] 2.2 `DebugOverlay` 遍历全部 `cacheStats` 并展示 `cacheEntries/used/capacity/evictions`；展示全部面板搜索状态与活动标记；事件流展示最近投影事件。
- [x] 2.3 `DebugOverlay` 刷新加入 `requestSeqRef` 代次栅栏、关闭/卸载失效与清快照、可读错误态及成功清除；按钮补 `type="button"`。

## 3. 验证

- [x] 3.1 目标测试先红（2 文件 7 failed）后绿（2 文件 13 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-diagnostic-overlay-coverage-fence --strict` 通过并归档主规范。
- [x] 3.4 扩展 light E2E `test_phase3_observability.py` 覆盖新展示项。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。
