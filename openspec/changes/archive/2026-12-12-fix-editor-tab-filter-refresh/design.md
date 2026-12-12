# Design

## Context

三个问题都在前端渲染层：

- `App.tsx` 按过滤条件是否为空决定是否挂载 `FilterBar`，所以过滤条出现/消失会改变编辑器上方高度。
- `EditorArea.tsx` 使用自定义标签组件，但关闭按钮复用了 dockview 的 `dv-default-tab-action` 类；dockview 样式对非激活标签设置 `visibility: hidden`。
- `LogViewer.tsx` 的行拉取只校验 `fileId + watch session + revision`，管线重跑（`updateTrigger` 变化）不参与响应校验。过滤前的大区间预取请求可能比过滤后的新请求更晚返回，并把旧行写入 `bridgedLines`。

## Goals / Non-Goals

**Goals:**

- 过滤条出现/移除时，标签栏与日志视图的纵向位置保持稳定。
- 多标签下所有标签的关闭按钮可见且可点击。
- 过滤/重索引后，晚到的旧行拉取响应不能覆盖新结果。
- 用可复现的单元测试和 e2e 测试锁定三个行为。

**Non-Goals:**

- 不改变过滤条的位置（仍位于标签栏上方），不重做标签栏布局。
- 不改变 dockview 的标签拖拽、右键菜单、分屏语义。
- 不新增后端接口，不改变管线缓存与搜索缓存策略。

## Decisions

### 1. 过滤条固定高度 + 空态

有活动文件时始终渲染 `FilterBar`，移除“无过滤条件返回 null”的早退；空态显示“无过滤条件”。汇总条使用固定高度（约 28px）并保持横向滚动，不再由内容决定高度。

备选方案：

- 把过滤 chip 放进 dockview 标签栏右侧：可完全消除额外行，但会挤占标签宽度，且分屏时需要按 group 解析各自文件，复杂度和回归面更大。
- 仅用绝对定位覆盖内容：不改变布局，但会遮挡首行日志，交互上不可接受。
- 保持条件挂载并做高度动画：仍有布局位移，不满足“页面不移动”。

### 2. 关闭按钮使用内联可见性

在自定义标签的 `.dv-default-tab-action` 元素上设置 `style={{ visibility: 'visible' }}`。内联样式优先级高于 dockview 的 `.dv-tab.dv-inactive-tab ... { visibility: hidden }`，无需依赖 CSS 导入顺序或 `!important`，且只影响自定义标签。

备选方案：

- 在全局 CSS 覆盖 dockview 规则：可行，但依赖样式加载顺序，主题/升级时容易回归。
- 仅 hover 时显示：这正是当前问题，不采用。

### 3. 数据版本守卫

在 `LogViewer` 内维护 `dataVersionRef`（单调递增）：

- `updateTrigger` 或 `viewKey` 变化时递增，并同时重置 `lastFetchRef`。
- 每次主预取与缺口补拉在发起时捕获当前版本。
- 响应返回后同时校验 `mountedRef`、`viewKey` 和数据版本；任一不匹配则直接丢弃，不写入 `bridgedLines`，也不推进 `lastFetchRef`。

这样旧请求即使更晚返回，也无法覆盖新版本已渲染的数据。版本只在真正的数据变化时递增，不会丢弃同一版本内的正常重叠请求。

备选方案：

- 只依赖 `lastFetchRef` / `pendingFetchRef`：无法区分同区间的新旧响应。
- 用 AbortController 取消旧请求：`readProcessedLines` 目前不接收 signal，且后端已发出的读取无法保证及时取消；响应侧丢弃更可靠。
- 在每次过滤后清空 `bridgedLines`：可避免旧内容残留，但会造成首屏闪烁，且旧响应仍可能写回，不能根治。

## Risks / Trade-offs

- [常驻过滤条占用约 28px 垂直空间] → 空态保持简洁，仅显示“过滤 / 无过滤条件”；相比布局跳动，稳定空间更可预期。
- [所有标签都显示 X 会增加标签宽度] → 关闭按钮保持紧凑（12px 图标、20px 命中区），并继续阻止 pointerdown 冒泡，避免误触拖拽。
- [数据版本误判导致请求被丢弃] → 版本只在 `updateTrigger`/`viewKey` 真正变化时递增；同一版本内的滚动请求不受影响；失败/空响应仍保留原有重试与对账路径。
- [大文件首屏延迟] → 本变更不增加请求数量，只丢弃过期响应；新版本请求仍由现有预取与对账逻辑触发。

## Migration Plan

无需迁移。纯前端行为修复，随下一次构建发布。

## Open Questions

无。
