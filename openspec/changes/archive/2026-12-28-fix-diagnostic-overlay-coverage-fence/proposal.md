# Proposal

## Why

- `DebugOverlay` 只展示当前活动面板的搜索状态（未按 `observability` 规范展示每个面板），缓存命中表硬编码 `pipeline`/`search` 两行（遗漏宿主已返回的 `level_stats`，也未展示 `DiagnosticsReport` 中的缓存条目/已用/容量/淘汰字段），事件流仅记录本地 `overlay opened` 占位、未接入工作区投影的真实最近事件。
- `DebugOverlay.refresh` 无请求代次栅栏：手动刷新与 3s 轮询并发时旧响应可覆盖新报告；关闭/卸载后在途响应仍写回状态，重新打开会短暂显示陈旧快照；诊断请求失败被静默吞掉，初始失败时永久停留“加载中...”。

## What Changes

- `frontend/src/store/workspaceProjection.ts` 增加有界（50 条）`recentEvents` 与共享 `summarizeRpcEvent`（跳过高频 `operationProgress`，仅记录已通过 sequence/revision 校验的事件），供诊断视图与其他观测 UI 复用。
- `frontend/src/components/DebugOverlay.tsx`：
  - 缓存命中表遍历全部 `cacheStats` 来源并展示缓存条目/已用/容量/淘汰摘要；
  - 搜索状态区展示全部面板（活动面板优先、标记 `(active)`）及 rank/index/searching/seq/findVisible；
  - 事件流改为渲染工作区投影的最近关键事件；
  - 刷新增加请求代次栅栏（仅最新请求提交）、关闭/卸载失效并清空旧快照、可读错误态与成功恢复；按钮显式 `type="button"`。
- 新增先红后绿组件测试与投影事件摘要单测，扩展 light E2E 断言覆盖 `level_stats`/缓存容量/真实事件流。

## Capabilities

### Modified Capabilities

- `observability`：修改「前端诊断视图与可开关入口」（全部面板/全部缓存来源/真实事件流），新增「诊断刷新响应栅栏与错误态」。

## Impact

- 仅 `frontend/src/store/workspaceProjection.ts`、`frontend/src/components/DebugOverlay.tsx`、对应测试与 `tests/e2e/test_phase3_observability.py`；后端协议/RPC/README/HelpPanel/版本号/依赖无变化。
