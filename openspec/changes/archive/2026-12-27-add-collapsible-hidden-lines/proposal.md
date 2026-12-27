# Proposal

## Why

当前过滤图层（关键词、级别、时间、范围、JSON 字段等）与搜索过滤模式会把不匹配的行直接从视图中移除。排障时用户需要查看命中行附近的上下文，却无法在不修改/清空过滤条件的情况下临时查看被隐藏的行；修改过滤条件又会重算计划并丢失当前浏览位置。

交互验证确认了 VS Code 风格的折叠方案：隐藏段默认折叠到上一行可见日志（前导隐藏段保留紧凑 `⋯` 占位），点击后在原位置展开为淡化的上下文行，文本按视口懒加载，不改变可见命中/搜索计数。该方案比直接显示全部行或独立上下文行更紧凑，并且在过滤严格时仍保持日志行的视觉密度。

## What Changes

- 新增宿主托管的显示行模型：在可见结果位图上按需计算隐藏段（零段块前缀 + rank/select，不物化全量隐藏段列表或补集位图），维护临时展开状态，提供显示行窗口读取、展开/折叠与物理行定位/自动展开能力。
- 新增显示行协议与布局元数据：`ReadDisplayRows`、`SetHiddenRunExpanded`、`RevealPhysicalLine`、搜索匹配/书签的物理行解析命令；快照与管线完成事件携带 `DisplayLayout`（显示行数、隐藏段数、展开段数、布局修订号）。
- 改造日志查看器：在过滤隐藏时显示折叠列与行末 `⋯` 按钮（前导隐藏段为紧凑 `⋯` 占位行），展开后以淡化上下文行渲染并支持选择/复制/右键/书签/本地搜索高亮；虚拟行号只显示可见行序号；占位行不读取文本，仅视口真实行懒加载。
- 统一搜索、跳转与状态栏语义：状态栏保持 `可见命中 / 原始总行` 并显示 `隐藏 N 段`；Ctrl+G 与当前物理行号使用物理行号；书签、工作区搜索、搜索匹配导航与搜索结果点击自动展开目标隐藏段并定位真实行；搜索匹配/rank/计数不因展开变化。
- 按 `DESIGN.md` 规范新增日志折叠上下文/占位/控件的语义颜色与组件规范，覆盖深浅主题及现有主题预设，并保持对比度、焦点可见与可访问名称。
- 更新相关 OpenSpec 能力规范与自动化测试（Rust 内核/宿主、Vitest、Playwright E2E）。

## Capabilities

### New Capabilities

- `hidden-line-folding`: 过滤隐藏行的折叠/展开显示模型、交互与懒加载、宿主显示坐标、自动展开导航、搜索计数解耦、状态栏口径及主题/无障碍规范。

### Modified Capabilities

- `log-viewer-rendering`: 日志行渲染增加折叠控件列、前导占位行、淡化上下文行、稳定虚拟行号与折叠控件键盘/辅助功能语义。
- `log-viewer-lazy-loading`: 行窗口读取改为显示行窗口，折叠占位不读取文本，展开/布局变化时刷新缓存并丢弃过期响应。
- `jump-navigation`: Ctrl+G 与当前行号改用物理行号，跳转到隐藏物理行时自动展开目标隐藏段并定位真实显示行。
- `search-results-ux`: 被过滤层隐藏的搜索结果不再禁用，点击后自动展开所在隐藏段并定位；悬停说明保留。
- `async-navigation-isolation`: 书签/搜索异步定位链路改为物理行解析 + 宿主展开定位，仍要求迟到响应不作用于已切换文件/面板。

## Impact

- Rust 内核：`crates/loglayer-core` 新增显示模型与隐藏段索引（位图零段查询），`bitmap.rs` 增加零段块统计/定位辅助。
- 本地宿主：`Session` 持有临时展示状态，`state.rs`/新增显示读取模块负责渲染显示行，`host.rs` 增加命令路由与只读模式放行；`FileSnapshot`/`PipelineFinished` 增加布局元数据。
- 协议：`crates/loglayer-protocol/src/rpc.rs` 新增显示行/布局 DTO 与命令/结果，重新生成 `frontend/src/generated/rpc`（协议版本同步递增）。
- 前端：`LogViewer`、`LogRow`、新增 `FoldPlaceholderRow`、`LogViewerOverlays`、`EditorArea`、`App`、`useSearch`、`useBookmarks`、`useBookmarkLogic`、`useUIState`、`StatusBar`、`SearchResultsPanel`、`SidebarView`、`theme.ts`/`presets.ts`、`index.css` 与 `DESIGN.md`。
- 测试：Rust 内核属性/对拍测试、host RPC 测试、前端 Vitest 组件/hook 测试、Playwright 折叠与自动展开 E2E。
