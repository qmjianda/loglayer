# Design

## Context

现状（参见 proposal.md - Why）有三类根因：

1. **视图生命周期**：`activeView` 同时驱动侧栏面板与主内容，`help` 会让侧栏三个面板都不渲染；`WorkspaceSearchPanel` 的状态是组件本地 state，卸载即丢。
2. **高亮链路**：工作区结果只调用 `handleJumpToLine` 设置当前行，没有把产生结果的查询写入目标面板的 per-tab 搜索状态，所以行内命中词没有 `<mark>`。
3. **rg 集成**：`search_matching.py`、`file_bridge.search_workspace`、`workers._run_layer_stats`、`workers.PipelineWorker`、`builtin/filter.py`、`builtin/level.py` 各自拼参数，规则不一致；`-e`、`--`、退出码检查缺失，导致前导 `-` 查询被当成选项、错误被 DEVNULL 吞掉。

约束：大文件搜索仍必须走 rg 流式读取，不能把整份文件读入内存；工作区搜索上限 1000 条；前端已有 zustand 与 per-tab 搜索状态，可复用而不是另造高亮渲染路径。

## Goals / Non-Goals

**Goals:**

- 一处构造所有 rg 命令，覆盖文件、stdin、目录三类目标。
- 工作区搜索使用结构化输出解析，错误可见。
- 工作区搜索状态跨视图保持，帮助不破坏侧栏。
- 点击结果后复用 per-tab 搜索高亮，不新增渲染分支。

**Non-Goals:**

- 不替换 ripgrep 二进制、不引入 Python 绑定或 Rust 扩展。
- 不重构过滤管线的多段 rg 链式模型（只统一参数构造与退出码检查）。
- 不改变工作区搜索的 REST 请求/响应主结构，不新增文件类型过滤。
- 不改变普通单文件搜索的交互与计数语义。

## Decisions

### 1. 统一 rg 命令构造模块

新增 `backend/loglayer/rg_command.py`（放在 loglayer 而非 bridge：内置图层也要用，避免 `loglayer.builtin → bridge` 的反向依赖；bridge 已依赖 loglayer）：

- `pattern_args(query, *, regex, case_sensitive, whole_word, invert=False)`：返回 `[-v?] [-F?] [-i?] [-w?] -e <query>`。**所有开关都在 `-e` 之前**，模式永远显式传给 `-e`，从根上消除前导 `-` 被当作选项的问题。
- `base_args(*, line_number, filename, only_matching, json_output)`：返回 `--no-heading --color never` 与格式开关；`--json` 时不再添加手工格式开关。
- `build_command(rg_path, query, *, target=None, ...)`：`base_args + pattern_args + ["--", target]`；`target` 可为文件、目录或 `-`（stdin）。
- `raise_for_returncode(returncode, stderr, context)`：0/1 视为正常（1 = 无匹配），其他抛出带 stderr 摘要的 `RipgrepError`。

已考虑方案：

- **Python 包装库/绑定**：ripgrep 没有官方稳定 Python 绑定，第三方包多是对二进制的薄封装；仍要处理同样的参数语义，收益低。保持自带二进制是发布包现状。
- **shell 字符串 + `shell=True`**：路径/查询转义风险更大，直接排除。
- **每处继续手写但补 `-e`**：重复代码仍会漂移，无法保证工作区/统计/过滤一致，故不采用。

各调用点迁移：

- `compute_search_matches`：`build_command(..., line_number=True, target=file_or_stdin)`，仍流式读行号。
- `search_workspace`：`build_command(..., json_output=True, target=root)`，逐行解析 `type=match` 的 `path.text / line_number / lines.text`。
- `_scan_log_level_stats`：`build_command(..., line_number=True, only_matching=True, target=file)`。
- `PipelineWorker`：每段用 `base_args(line_number=首段) + layer.get_rg_args() + ["--", file_or_stdin]`；首段之外不重复行号。读完 stdout 后等待所有进程并检查退出码（1 允许），把错误交给现有 `error` 信号。
- `StatsWorker`：父过滤与最终查询都用同一 builder；`wholeWord` 纳入统计配置。
- `FilterLayer` / `LevelLayer`：`get_rg_args` 改为调用 `pattern_args`，保持图层 API 不变。

### 2. 工作区搜索结构化解析

`rg --json` 每个匹配输出一条独立 JSON，路径/行号/内容分字段，不再依赖 `path:line:content` 的冒号切分；兼容 Windows 盘符、文件名含冒号、内容含冒号。达到 `max_results` 后主动 terminate 并标记 truncated，此时忽略终止导致的非零退出码；非 truncated 的退出码交给 `raise_for_returncode`。stderr 保留用于把非法正则转成可读错误。

### 3. 工作区搜索状态 store

新增 `frontend/src/store/workspaceSearchStore.ts`（zustand）：

- 字段：`rootPath`、`query`、`config`、`result`、`lastQuery`、`lastConfig`、`error`。
- `ensureRoot(path)`：根目录变化时重置，避免把旧工作区结果显示到新工作区。
- 搜索成功写入 `result + lastQuery + lastConfig`；失败写入 `error`。组件只保留 `loading`、abort/seq 等瞬态控制。
- 组件卸载不再清 store；重新挂载读取同一 root 的状态。切换工作区时 `ensureRoot` 清空。

已考虑方案：把 state 提升到 App 的 hook。可行但会让 App 编排层继续膨胀，且状态在 App 生命周期内本就不该跟侧栏视图绑定；store 与现有 `searchStore` 模式一致，单测可直接重置。

### 4. 侧栏视图与帮助解耦

`useUIState` 维护 `lastSidebarView`（`main|search|workspace`），`activeView` 仍可包含 `help`：

- `activeView === 'help'` 时，侧栏渲染 `lastSidebarView` 对应面板；Sidebar 图标高亮 help。
- 点击任意侧栏视图会更新 `activeView` 并自然离开帮助。
- 主内容仍是 `activeView === 'help' ? HelpPanel : EditorArea`。

备选：把帮助做成全屏 overlay。会改变用户对“帮助是文档视图”的预期，且现有 `HelpPanel` 已按主内容设计，故不采用。

### 5. 顶部命令入口居中

标题栏改为三列网格 `grid-cols-[1fr_auto_1fr]`：左列品牌、中列命令按钮（`w-full max-w-md`）、右列状态与按钮（`justify-self-end`）。三列各占一份，中间列不参与左右宽度差分配；窄屏仍按现有 `hidden sm:flex` 隐藏。已考虑绝对定位居中：会与右侧控件重叠，且无障碍顺序变差，不采用。

### 6. 跳转高亮复用 per-tab 搜索

`panelIdForFile(path)` 已是路径稳定 hash，因此点击工作区结果时可直接：

1. `ensureTab(panelId)`；
2. `setQuery(panelId, 结果查询词)`；
3. `setConfig(panelId, { ...结果配置, mode: 'highlight' })`；
4. 继续走现有 `handleWorkspaceResult` 的 physical→visual 定位。

面板尚未创建时状态先写入 store，EditorArea 创建面板后 `ensureTab` 不会覆盖；已打开的后台面板会立即获得该词，并在激活时由 `useSearch` 同步到后端搜索。这样命中词 `<mark>`、F3 导航、状态栏计数全部复用现有能力。

`WorkspaceSearchPanel` 的 `onOpenResult` 增加 query/config 参数；`lastQuery/lastConfig` 必须来自产生当前结果的搜索，而不是输入框当前值。

## Risks / Trade-offs

- **`--json` 比纯文本略慢/输出更大** → 仅用于工作区搜索（上限 1000 条），单文件行号扫描仍用文本输出。
- **应用工作区查询会覆盖目标面板原有搜索词** → 这是点击结果的显式意图；仅影响目标面板，且用户可再次搜索覆盖。
- **状态 store 常驻内存保存 1000 条结果** → 单工作区单份结果，可接受；切换根目录立即释放。
- **帮助视图保留侧栏后布局更复杂** → 用 `lastSidebarView` 单一状态派生，SidebarView 冒烟测试覆盖。
- **链式过滤的物理行号前缀仍可能被后续 rg 匹配** → 本次不改变链式模型，只统一命令与错误；如出现误匹配另立变更评估。
- **统计分布的分桶行号在父过滤链中并非物理行号** → 既有行为，本次不扩大范围；统一 builder 不改变该语义，后续可单独修复。

## Migration Plan

1. 先加后端 `rg_command` 单测与失败用例（红），再迁移各调用点（绿）。
2. 前端先加 workspace-search store/组件测试（红），再改组件与 App（绿）。
3. e2e 覆盖居中、帮助保留侧栏、跳转高亮；最后跑 pytest、vitest、tsc、lint、ruff。
4. 无数据迁移；回滚按文件粒度恢复，REST 契约未变。

## Open Questions

无。
