# Design

## 折叠状态保留
- `DisplayState::reset_for_plan` 比较 `(universe, visible_len, visible bitmap)`：内容一致时直接返回，不改展开集合、贡献表与 `layout_revision`；可见集合实际变化才重置并递增修订号。
- 宿主 ApplyView 计划缓存键序列化 `SearchConfigDto` 时置 `include_hidden = false`；`include_hidden` 只影响会话有效匹配层，不参与计划计算。

## 大文件稳定与白屏恢复
- 管线/监视/布局事件的布局字段与有效匹配数按修订号单调应用：`applyDisplayLayoutFields`、`applyDisplayLayoutToFiles`、`applySearchMatchCount`（`searchLayoutRevision`）；`FileLoaded` 是打开/重开新会话的权威快照，直接以其布局替换旧会话布局。
- `readDisplayRows` 在 RPC 返回 stale 时用无版本过滤条件回读一次，带最新 layout 返回供上层校正修订号。
- LogViewer 记录展开段数量：仅展开段数量变化（折叠/展开/全部折叠/计划重置清除展开）时清空行缓存；普通计划刷新保留已渲染行。读取失败/空响应通过 `retryNonce` 200ms 后重试并清理定时器。
- `ReadDisplayRows` 连续物理行使用 `read_physical_window` 批量读取，恢复大窗口线性读取性能。
