## Why

文件监视目前只检测 mtime，后端仍使用旧的行偏移索引，因此追加日志不会进入可视数据，且前端可能在用户不希望时强制跳到文件末尾。日志分析和实时排障都依赖可靠的 tail 体验，现在需要把“发现变化”推进为安全、可恢复的增量索引与跟随行为。

## What Changes

- 为已打开文件增加追加内容的增量行索引和数据刷新能力，避免每次追加都完整重建索引。
- 区分文件追加、截断、替换/轮转和不可访问等变化，必要时安全地放弃旧会话结果并重建索引。
- 将新增行数、文件变化类型和刷新状态反馈给前端，并在刷新期间保持已有视图可用。
- 增加明确的 Follow 模式：用户位于文件尾部时可自动跟随；用户正在查看历史位置时仅提示新增内容，不强制滚动。
- 保持图层、搜索、书签和虚拟滚动结果与新索引的一致性，避免旧缓存或旧异步结果覆盖刷新后的状态。

## Capabilities

### New Capabilities

- `incremental-file-watch-tail`: 监视本地日志文件变化，增量更新索引与可见数据，并提供可控的新增内容跟随体验。

### Modified Capabilities

<!-- 现有能力的需求暂不直接修改；增量监视与 Follow 行为作为独立能力定义。 -->

## Impact

- 后端：`backend/main.py` 的文件信息接口、`backend/bridge/file_bridge.py` 的会话/索引生命周期、`backend/bridge/workers.py` 的增量索引与取消、缓存失效和 WebSocket 状态信号。
- 前端：`frontend/src/hooks/useFileWatch.ts`、`App.tsx`、`LogViewer.tsx` 及状态栏/新增内容提示交互。
- 缓存与一致性：文件偏移索引、pipeline/search/rendering cache 需要按追加、截断和轮转正确失效或增量更新。
- 测试：追加、截断、轮转、文件暂时不可访问、Follow 开关、非尾部提示、搜索/过滤后刷新和大文件性能回归测试。
- 不引入新的运行时依赖；继续支持本地 FastAPI 服务、mmap 和现有 ripgrep 管线。
