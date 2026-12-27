# Tasks

## 1. 规格与类型
- [x] 1.1 编写 `hidden-line-folding-controls`、`search-results-ux`、`shortcut-discovery` delta spec 并通过 `openspec-cn validate`。
- [x] 1.2 协议/核心配置新增 `include_hidden`（默认 false）与 `CollapseAllHiddenRuns` 命令、布局响应附带有效匹配数；重新生成 TS 类型。

## 2. Rust 内核与宿主
- [x] 2.1 `DisplayState::collapse_all()` 与单测（幂等、布局修订、前导占位恢复、展开段清理）。
- [x] 2.2 Session 有效匹配计算（随计划/布局失效缓存；展开/折叠/全部折叠/过滤模式/缓存命中场景）与单测。
- [x] 2.3 host 路由 `CollapseAllHiddenRuns`、布局响应 matchCount 同步、只读放行、搜索/书签/结果/诊断读取有效匹配；host 单测。

## 3. 前端
- [x] 3.1 搜索配置 `includeHidden` 默认 false：searchStore/per-tab、配置 key、搜索历史规范化与回退测试。
- [x] 3.2 `EditorFindWidget`/`SearchPanel` 增加“搜索折叠行”开关与单测；`useSearch` 传参与配置变化重置测试。
- [x] 3.3 布局变化同步有效匹配数：`bridge_client` 新 helper/响应字段、`useDisplayNavigation`、App 状态栏计数、搜索结果刷新/rank 收敛；Vitest。
- [x] 3.4 `FilterBar` “全部折叠”按钮、命令面板命令、`Mod+Alt+[` 快捷键（含输入态让位）、快捷键注册表；Vitest + E2E。

## 4. 验证
- [x] 4.1 新增/更新 E2E：默认关闭排除折叠命中、展开后可搜索、开启开关隐藏命中可 F3 自动展开、全部折叠按钮与快捷键。
- [x] 4.2 `cargo test --workspace`、`npm run protocol:check`、`npm run build`、`npm run lint`、`npm run format:check`、`npm test`、light E2E、改动行覆盖率通过。
