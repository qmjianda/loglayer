# Proposal

## Why

- 日志右键菜单在空白区域（未命中任何日志行）或骨架占位行（显示行数据尚未返回）上仍展示“切换书签/复制整行/复制整行（含行号）”；点击“切换书签”会把 `undefined` 或可视行索引兜底为物理行号传给前端乐观状态与 RPC：过滤视图下骨架行会书签错误物理行，空白区域会写入 `"undefined"` 键并发出非法请求。
- “展开 JSON”依据选中文本判定，但浮层实际展开的是整行内容：选中 JSON 文本而当前行不是 JSON 时会弹出“无效的 JSON”，无已解析行时点击则无任何效果。
- `useBookmarks` 的写入/跳转入口不做行号类型与范围校验，非法调用可污染模块级缓存与乐观状态。

## What Changes

- `LogViewer` 打开右键菜单前解析显示行：仅当目标行已加载（可取得物理行号）或存在选区时打开菜单；仅对已解析行写入 `lineIndex`，不再用可视索引兜底。
- `LogViewerOverlays` 仅在 `displayRows` 中解析出物理行时渲染行操作（切换书签/复制整行/含行号）与“展开 JSON”，且“展开 JSON”按行内容判定，所有回调只使用已解析物理行号。
- `useBookmarks` 统一校验行索引为非负安全整数，非法索引不触发乐观更新、缓存写入或 RPC。
- 新增先红后绿组件测试与 light E2E（含浅色主题对比度与空白区域无菜单）并更新 OpenSpec。

## Capabilities

### Modified Capabilities

- `log-overlays`：新增日志右键菜单行操作前提与索引语义要求。
- `bookmark-index-validation`：新增前端书签写入/跳转入口行索引防线要求。

## Impact

- 仅前端 `LogViewer.tsx`、`LogViewerOverlays.tsx`、`useBookmarks.ts`、对应测试与 `tests/e2e/test_analysis_workflow.py`；后端协议/RPC/README/HelpPanel/版本号/依赖无变化。
