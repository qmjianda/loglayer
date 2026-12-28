# Design

## 搜索折叠行选项

- `SearchConfig` / `SearchConfigDto` 新增 `include_hidden: bool`，缺省 `false`（兼容旧配置/历史时默认关闭）。
- 搜索仍先对全部物理行计算原始匹配集（`PlanResult` 保留原始匹配）；
- `include_hidden = true`：沿用现状，匹配集为原始匹配，F3/结果点击隐藏命中时由宿主自动展开；
- `include_hidden = false`：有效匹配 = 原始匹配 ∩ 当前显示的真实行（`visible` 基准可见行 ∪ 已展开隐藏段）。仅排除当前处于折叠状态的隐藏段；用户展开后该段内匹配进入有效匹配，折叠后退出。
  - 过滤模式（搜索过滤）结果仍按 `base ∩ matches` 计算，开关不改变过滤结果本身；开关主要影响高亮模式的计数/rank/结果面板。
  - 有效匹配位图按 `(plan 引用, include_hidden, layout_revision, expanded 集合)` 缓存，布局变化或计划变化时失效重算；只遍历显式展开段，不物化全部隐藏段。
- 受影响的命令统一读取有效匹配：`match_len`、`GetSearchMatchPhysical`、`GetNearestSearchRankAtPhysical`、`GetSearchMatchesRange`、`GetSearchResultsPage`、`GetNearestSearchRank`、`GetSearchMatchIndex`、快照/事件/诊断的匹配计数。
- 布局修改命令（`SetHiddenRunExpanded`、`RevealPhysicalLine`、`CollapseAllHiddenRuns`）的响应附带当前有效匹配数（`LayoutResult` 扩展或新 DTO），前端据此更新状态栏匹配计数与搜索结果刷新；若当前 rank 越界则按既有收缩规则重置/重新定位。
- UI：`EditorFindWidget` 与 `SearchPanel` 增加图标开关按钮（`aria-pressed`、`title`/`aria-label`，如“搜索折叠行”），默认未按下；开启提示说明会搜索折叠文本并自动展开。搜索配置 key、per-tab store、搜索历史 config 均包含该字段；旧历史缺失时归并为 `false`。

## 全部折叠

- 内核 `DisplayState::collapse_all()`：清空 `expanded` 集合；仅当原先存在展开段时递增 `layout_revision` 并刷新布局（`display_len`/`expanded_run_count`），不构造隐藏段列表或补集位图。
- 协议新增 `CollapseAllHiddenRuns { file_id }`，结果复用布局响应（含有效匹配数）；actor 串行执行并遵守 read-only 放行（临时显示状态），组合器 bump workspace revision 仅在布局实际变化时发生。
- 前端 `bridge_client.collapseAllHiddenRuns` + `useDisplayNavigation.collapseAllHiddenRuns`：应用返回布局/匹配数；供 `FilterBar` 按钮、命令面板命令与快捷键共用。
- `FilterBar` 在 `hiddenRunCount > 0` 时显示紧凑“全部折叠”按钮，`expandedRunCount === 0` 时禁用；使用 Lucide 图标、`aria-label`、`title` 含快捷键提示。
- 快捷键 `Mod+Alt+[` 登记到 `SHORTCUTS`（分类“面板”），在全局快捷键处理中识别（使用 `event.code === 'BracketLeft'` 兼容 macOS Option 组合）；输入控件内跳过，避免干扰文本输入。命令面板增加“折叠全部隐藏段”。
