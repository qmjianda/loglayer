# 分析工作流产品化设计

## Context

现有能力边界：前端 `App.tsx` 编排文件/图层/搜索；后端 `FileBridge` 持有会话，`SearchPipeline` 负责单文件搜索；`LogExporter` 已能导出过滤后的可见行到服务器路径。本次在此基础上补齐工作区搜索、级别快速过滤、浏览器导出、最近文件与标签导航，不改变索引/渲染核心。

## Goals / Non-Goals

**Goals:**

- 排障时可以在工作区范围内搜索并直接跳到文件行。
- 级别统计成为可操作过滤器，当前过滤条件始终可见可撤销。
- 当前视图可以导出为常用格式，复制动作覆盖常见需求。
- 关闭标签可恢复，最近文件跨会话可用，标签能表达监视/过滤状态。

**Non-Goals:**

- 不做跨文件合并视图、文件对比或数据库式结构化查询。
- 不实现浏览器本地文件系统权限 API（File System Access）或上传后持久化。
- 不改变现有图层/搜索算法和虚拟滚动机制。

## Decisions

### 1. 级别快速过滤是一个受控的快速 LEVEL 图层

- 使用固定 id `quick-level-filter`、`config.quickLevelFilter = true` 的 LEVEL 图层。
- 点击统计：无该层则创建（levels=[level]），已有则切换 level；空集合删除该层。
- 快速切换使用 `updateLayers(..., skipHistory=true)`，避免污染图层撤销历史；用户仍可在图层面板中编辑/删除它。
- `FilterBar` 从图层列表推导当前有效的过滤层（FILTER/LEVEL/RANGE/TIME_RANGE/TRANSFORM），并显示搜索过滤条件；每个 chip 可移除，点击 chip 选中对应图层显示配置。
- 不新增全局 filter store，避免与图层/搜索双写。

### 2. 工作区搜索放在后端，逐文件分组返回

新增 `POST /api/search_workspace`：
- 入参 `root/query/regex/case_sensitive/whole_word/max_results`。
- 使用自带 ripgrep，`--line-number --no-heading --with-filename --color never`，按流读取输出，达到上限即终止并标记 `truncated`。
- 解析 `path:line:content`（兼容 Windows 盘符冒号），按相对路径分组，返回绝对路径、文件名、匹配行号（1-based）和内容。
- 错误（目录不存在/rg 失败）返回 `error` 字段，不抛出 500。
- 不限制扩展名，工作区中的日志/JSON/文本都可以命中；由 `max_results` 控制成本。

前端新增 `workspace` 侧栏视图：
- 独立的输入/选项/结果组件，不影响当前文件的 per-tab 搜索状态。
- `Ctrl/Cmd + Shift + F` 打开；命令面板提供入口。
- 结果按文件分组、命中文本高亮；点击结果通过 App 的“打开并跳转”流程定位行。新文件用 pending jump，等 `fileLoaded` 后再跳。

### 3. 导出走浏览器下载，保留服务器路径导出接口

- `LogExporter` 抽出可见行收集逻辑，新增 `render_visible_content`，上限 100000 行。
- `POST /api/export_visible_content` 返回 `{content, filename, truncated}`；前端用 Blob 触发下载，不要求用户填写服务器路径。
- 命令面板提供 TXT/JSON/CSV 三个命令，导出成功/截断给出 Toast。
- 复制整行增加“含行号”菜单项，行号使用物理行号（过滤视图下仍有意义）。

### 4. 最近文件与标签导航使用前端轻量状态

- `useRecentFiles` 使用 localStorage（key `loglayer_recent_files`），最多 12 条，按绝对路径去重，记录 name/path/lastOpened。
- `onFileLoaded` 时写入最近文件；UnifiedPanel 增加“最近文件”区，支持点击打开和删除；无工作区时也可用。
- 关闭标签栈保存在 `App` 内存（不持久化），`handleFileClosed` 入栈；重开命令弹出最近一条，已打开则激活，否则重新打开文件。
- 自定义 dockview `defaultTabComponent`：在文件名旁显示监视绿点、搜索过滤蓝色标记；关闭按钮保持原生行为。tab 组件通过 `EditorAreaContext` 读取 files/watch，通过 searchStore 读取 per-tab 搜索状态。
- 重开快捷键暂定 `Ctrl/Cmd + Alt + T`，避免与现有监视 `Ctrl/Cmd + Shift + T` 冲突。

## Risks / Trade-offs

- 工作区搜索在大目录/大文件上可能耗时；用结果上限和流式读取控制，后续可增加取消/进度。
- 快速等级过滤与用户手建 LEVEL 图层并存，汇总条会显示两者；这是有意行为，避免覆盖用户配置。
- 最近文件只存 localStorage，不随工作区迁移；工作区历史仍由 `.loglayer` 负责，两者互补。
- 自定义 tab 若与 dockview 内部拖拽/关闭行为冲突，保留 `DockviewDefaultTab` 的类名和结构，并用 e2e 覆盖关闭/拖拽。
