# Tasks

## 1. 后端 rg 命令统一构造（ATDD）

- [x] 1.1 新增 `tests/unit/test_rg_command.py` 验收测试：前导 `-` 字面查询、选项在 `-e` 之前、`--` 分隔目标、非 0/1 退出码错误；运行确认失败（红）
- [x] 1.2 实现 `backend/loglayer/rg_command.py`（`pattern_args` / `base_args` / `build_command` / `raise_for_returncode`），运行 1.1 测试通过（绿）
- [x] 1.3 为 `compute_search_matches` 增加 `-ERROR` 回归测试并迁移到统一 builder，确认测试通过
- [x] 1.4 迁移 `FilterLayer` / `LevelLayer` 的 `get_rg_args` 到 `pattern_args`，确认既有图层测试通过
- [x] 1.5 迁移 `PipelineWorker` 的链式命令到统一 builder，并在读取结束后检查所有 rg 退出码；用管线过滤测试验证错误可上报
- [x] 1.6 迁移 `StatsWorker._run_layer_stats` 到统一 builder，补齐 `wholeWord` 配置，并增加前导 `-` 查询统计测试

## 2. 工作区搜索后端结构化解析

- [x] 2.1 在 `tests/integration/test_workspace_search.py` 增加非法正则返回错误、前导 `-` 字面查询、路径/内容含冒号用例，运行确认失败（红）
- [x] 2.2 `search_workspace` 改用 `rg --json` 流式解析，保留上限/截断终止逻辑，非截断的退出码 2 返回可读错误；运行 2.1 通过（绿）
- [x] 2.3 验证工作区搜索仍按文件分组、1-based 行号、`durationMs` 字段不变（既有集成测试通过）

## 3. 前端工作区搜索状态与跳转高亮（ATDD）

- [x] 3.1 新增 `workspaceSearchStore.test.ts` 与组件测试：卸载重挂后查询/结果保留、根目录变化重置；运行确认失败（红）
- [x] 3.2 实现 `frontend/src/store/workspaceSearchStore.ts` 并让 `WorkspaceSearchPanel` 读写 store；运行 3.1 通过（绿）
- [x] 3.3 扩展 `onOpenResult` 传递产生结果的 query/config，组件测试断言参数正确
- [x] 3.4 `App.handleWorkspaceResult` 通过 `panelIdForFile(path)` 写入目标面板 per-tab 搜索状态（`mode: 'highlight'`），并保留现有 physical→visual 定位；验证已打开后台文件与新开文件两条路径
- [x] 3.5 非法正则错误在面板显示并保留输入/重试；组件测试覆盖

## 4. 侧栏/帮助与顶部命令入口

- [x] 4.1 `useUIState` 增加 `lastSidebarView` 派生 `sidebarView`，`activeView='help'` 时侧栏仍渲染上一视图；添加 hook 测试：workspace→help 保持 workspace，选择其他视图后更新
- [x] 4.2 `SidebarView`/`App` 接入 `sidebarView`，添加组件测试确认 help 激活时侧栏仍渲染工作区搜索内容
- [x] 4.3 顶部标题栏改为三列网格并居中命令入口；e2e 断言入口中心与标题栏中心偏差 ≤ 2px

## 5. 集成验证

- [x] 5.1 e2e：工作区搜索点击结果后目标行与命中词高亮；打开帮助后侧栏结果仍在，返回后可直接继续使用
- [x] 5.2 运行 `python3 -m pytest`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`ruff check backend tests`，全部通过
- [x] 5.3 更新 `openspec/changes/fix-search-ux-and-rg-integration/tasks.md` 勾选完成项，并运行 `openspec-cn validate fix-search-ux-and-rg-integration --strict`

## Workflow follow-up

- 在验收测试全绿、质量门槛通过后归档该变更。
