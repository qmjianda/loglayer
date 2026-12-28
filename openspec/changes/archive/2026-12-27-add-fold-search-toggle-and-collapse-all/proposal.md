# Proposal

## Why

过滤隐藏行折叠后，搜索默认仍会命中折叠段中的文本并计数：排障时用户可能只想搜索当前可见内容，折叠段带来的隐藏命中会干扰计数与 F3 导航；另一方面，用户逐段展开隐藏段后缺少一次性恢复全部折叠的入口。需要增加“搜索折叠行”开关（默认关闭）与“全部折叠”快捷按钮/命令/快捷键。

## What Changes

- 搜索配置新增 `include_hidden`（默认 `false`）：关闭时搜索匹配仅覆盖当前显示的真实行（基准可见行 + 已展开隐藏段），不搜索处于折叠状态的隐藏段；展开/折叠与计划变化动态更新有效匹配计数、rank 与搜索结果。
- 查找条与侧栏搜索面板增加“搜索折叠行”图标开关与无障碍提示；搜索历史持久化该选项，搜索配置 key 与计划缓存键包含该字段。
- 新增宿主 `CollapseAllHiddenRuns` 命令与内核 `DisplayState::collapse_all()`：清空已展开隐藏段（不物化隐藏段列表），返回最新布局与有效匹配数；只读模式放行。
- 过滤栏增加“全部折叠”按钮、命令面板命令与全局快捷键 `Mod+Alt+[`；仅在存在隐藏段时显示，无展开段时禁用。
- 布局变化导致有效匹配数变化时，前端同步状态栏计数、搜索结果列表与当前匹配 rank，避免计数/高亮错位。

## Capabilities

### New Capabilities

- `hidden-line-folding-controls`: 折叠隐藏行的搜索范围开关（默认关闭、仅排除折叠段）与全部折叠操作（宿主命令、UI 按钮、命令面板、快捷键、布局/匹配同步）。

### Modified Capabilities

- `search-results-ux`: 折叠布局变化导致有效匹配变化时刷新搜索结果列表与当前匹配；被排除的折叠命中不显示，展开后可重新出现。
- `shortcut-discovery`: 注册“全部折叠”全局快捷键与命令面板入口，并遵循平台显示与输入态约束。

## Impact

- Rust 内核：`DisplayState::collapse_all()`、有效匹配计算（随布局修订变化按需计算，不物化全部隐藏段）；搜索配置解析新增 `include_hidden` 默认 false。
- 宿主/协议：`SearchConfigDto` 增加 `include_hidden`、新增 `CollapseAllHiddenRuns` 命令及布局/匹配同步字段；重新生成前端协议类型。
- 前端：`EditorFindWidget`、`SearchPanel`、搜索配置/store/历史、`useSearch`、`SearchResultsPanel`、`FilterBar`、`useDisplayNavigation`、`bridge_client`、`shortcuts.ts`、`useCommands`。
- 测试：Rust 单测、Vitest 配置/组件/hook 测试与 Playwright E2E（默认关闭、展开后可搜索、开启后自动展开、全部折叠按钮/快捷键）。
