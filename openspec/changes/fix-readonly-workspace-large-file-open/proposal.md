# Proposal

## Why

用户反馈两个阻塞问题：

1. 打开数千万行的 fio 写入日志时，滚动条无法拖到全文（只能移动几百行），且加载进度条不移动。
   - 前端 `useSearch` 的 400ms 防抖在索引尚未完成时调用 `sync_all`；后端会话已进入 `_sessions`，空图层/空搜索走 `_start_pipeline` 的 empty 分支，提前发出 `pipelineFinished(fileId, 0, 0)` 与 `operationStatusChanged("ready")`。前端 `onPipelineFinished` 据此把 `lineCount` 写成 0、清空 `indexingFileIds` 与 `isProcessing`，导致索引进度条/覆盖层在 `fileLoaded` 前消失，剩余索引期间只剩骨架屏。
   - Overview Ruler 是 `right: 0`、宽 12px、不透明且 `pointer-events: none` 的兄弟覆盖层，正好盖住 Chromium 10px 原生滚动条；其自带的 5px 视口指示条不可拖动，用户拖它时事件落到原生滚动条轨道上，只能按页移动几百行，无法全文拖拽。
2. 日志目录内 `.loglayer` 无权限创建（或同名文件占用）时，`open_file` 内 `set_workspace_dir` 初始化 `SqliteMetadataCache` / `WorkspaceStore` 抛出 `PermissionError` / `OSError` / `sqlite3.Error`，被 `open_file` 宽泛 `except` 吞掉并返回 `False`；前端清理 loading 后文件条目仍是 `lineCount=0`，界面显示可显示内容为空。

## What Changes

- **工作区持久化降级**：`FileBridge` 在 `.loglayer` 不可写时降级为无缓存/无工作区存储继续打开并索引文件；记住失败工作区避免每次操作重试，切换工作区后重置并可恢复持久化。`WorkspaceStore` / `SqliteMetadataCache` 直接初始化的异常契约保持不变（损坏隔离、权限错误仍抛出）。
- **索引期管线隔离**：后端在索引进行中把 `sync_layers` / `search_ripgrep` 等触发的 `_start_pipeline` 延迟到 `fileLoaded` 之后执行；索引期间不发出提前的 `pipelineFinished` / `ready`；前端在文件仍处于索引进度态时忽略提前到达的 `pipelineFinished`，避免进度条与行数被清零。
- **Overview Ruler 与滚动条共存**：ruler 放到原生滚动条左侧（按实测滚动条宽度偏移），支持点击/拖动按全量滚动范围定位（pointer capture + 纯函数映射），并转发滚轮事件；保持不贡献 `scrollHeight`。

## Capabilities

### Modified Capabilities

- `workspace-persistence`: 增加工作区目录不可写时的降级打开与恢复行为。
- `loading-skeletons`: 索引进度必须持续到 `fileLoaded`，不得被空管线同步提前清除。
- `log-viewer-rendering`: Overview Ruler 不遮挡原生滚动条且支持拖动全量定位。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/bridge/session.py`
- 前端：`frontend/src/components/LogViewer.tsx`、`frontend/src/hooks/useViewerGeometry.ts`、`frontend/src/utils/viewerGeometry.ts`、`frontend/src/App.tsx`
- 测试：`tests/unit/`（工作区不可写降级、索引期管线隔离）、`frontend/src/utils/viewerGeometry.test.ts`、`frontend/src/components/LogViewer.ruler.test.tsx`、`tests/e2e/`（ruler 拖动全量定位，可选）
