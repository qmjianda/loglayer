# Tasks

## 1. Rust 内核显示模型（ATDD：先写失败测试）

- [x] 1.1 为 `LineBitmap` 增加零段块前缀/块内定位辅助与单测（稀疏/稠密、边界 63/64、4095/4096/4097、随机位图对拍）；验证：`cargo test -p loglayer-core bitmap` 红→绿。
- [x] 1.2 新增 `crates/loglayer-core/src/display.rs`：`HiddenRunIndex`、`DisplayState`（折叠/展开/物理 reveal/显示行窗口/布局修订）与朴素参考实现对拍测试（含全可见、全隐藏、前导/尾部/交替隐藏、大位图）；验证：`cargo test -p loglayer-core display` 通过。

## 2. 协议与宿主集成

- [x] 2.1 `loglayer-protocol` 增加 `DisplayLayout`、`FoldInfo`、`DisplayRow`、`DisplayRows` 与 `ReadDisplayRows`/`SetHiddenRunExpanded`/`RevealPhysicalLine`/`GetSearchMatchPhysical`/`GetNearestSearchRankAtPhysical`/`GetNearestBookmarkPhysical` 命令/结果；`FileSnapshot`/`PipelineFinished` 增加 `displayLayout`；递增 `RPC_PROTOCOL_VERSION` 并生成前端类型；验证：`npm run protocol:generate && npm run protocol:check`。
- [x] 2.2 `Session` 增加 `display` 状态与 `replace_result`，打开初始化、`CommitPlan`/`CommitEncoding`/watch 刷新重置展开；新增显示行读取渲染模块（占位行不读文本，行行返回渲染段/行样式/fold/visualIndex/hidden）；验证：host/session 单测覆盖布局重置、占位无文本、上下文行渲染与截断/Transform。
- [x] 2.3 `host.rs` 路由新命令：读路径 `ReadDisplayRows`（session/revision/layoutRevision 校验与窗口 clamp）、搜索/书签物理行解析；actor 处理 `SetHiddenRunExpanded`/`RevealPhysicalLine`（非法输入、幂等、布局/可见/匹配计数不变、read-only 放行、越界物理行）；更新 `FileSnapshot`/`PipelineFinished` 布局字段与诊断；验证：新增 host 测试红→绿，`cargo test --workspace`。

## 3. 前端 UI 与设计系统（先写失败测试）

- [x] 3.1 扩展 `theme.ts`、`theme/presets.ts`、`index.css` 与 `DESIGN.md` 折叠语义 Token/组件规范；`designSystem.test.ts` 增加上下文/占位/控件对比度断言；验证：`npm test -- designSystem` 通过。
- [x] 3.2 `LogRow` 支持折叠列/折叠按钮/行末 `⋯`/上下文淡化样式/稳定 `visualIndex`/隐藏上下文交互；新增 `FoldPlaceholderRow`（独立 `.log-fold-placeholder` 节点、点击与 Enter/Space、无可见计数）；`constants.ts` gutter 宽度含折叠列；验证：`LogRow`/占位组件 Vitest 红→绿。
- [x] 3.3 `LogViewer` 切换为 `readDisplayRows` 显示行缓存与窗口拉取（占位有效、过期布局/数据版本丢弃、布局缓存失效、折叠/占位点击回调、`LogViewerOverlays` 适配、`onLineClick` 传物理行、折叠加高亮/书签/复制/本地搜索高亮）；更新现有 LogViewer 测试 mock；验证：`npm test -- LogViewer` 通过。
- [x] 3.4 `App`/`EditorArea`/`FileData` 布局状态流转（FileLoaded/PipelineFinished/展开/自动展开）、`StatusBar` 隐藏段计数与物理当前行、`EditorGoToLineWidget`/Ctrl+G 物理行号、通用 `revealPhysicalAndJump`；`useUIState` 物理高亮状态；验证：StatusBar/useUIState/相关测试通过。
- [x] 3.5 搜索与书签导航改造：`useSearch`（物理行 rank/physical 解析、`jumpToRank` 物理行）、`useBookmarkLogic`（物理书签+reveal+布局回调+隔离）、`useBookmarks`（reveal+布局回调+隔离）、`SidebarView`/工作区搜索/CLI 跳转 reveal，`SearchResultsPanel` 隐藏结果可点击与 tooltip；更新相关 Vitest；验证：`npm test -- useSearch useBookmarks useBookmarkLogic SearchResultsPanel SidebarView` 通过。

## 4. E2E 与整体验证

- [x] 4.1 新增 `tests/e2e/test_hidden_line_folding.py`：折叠锚点/前导占位无可见计数、展开淡化上下文、状态栏计数不变、Ctrl+G 隐藏物理行自动展开、隐藏搜索结果/F3 隐藏匹配自动展开、书签隐藏行跳转自动展开、空结果全隐藏占位。
- [x] 4.2 运行相关既有 E2E（过滤滚动归零、书签过滤索引、搜索过滤模式、Ctrl+G、插件/分析工作流）并修复回归；验证：`npm run e2e`（或 light 全量，按环境）。
- [x] 4.3 质量门槛：`cargo test --workspace`、`npm run protocol:check`、`npm run build`、`npm run lint`、`npm run format:check`、`npm test` 全绿；逐项回勾任务。
