# AGENTS.md - LogLayer Agent Guidelines

高性能日志分析工具（React 前端 + Python/FastAPI 本地服务后端，浏览器访问）。代码注释与文档多为中文。

## 项目概况

| 维度 | 描述 |
|:-----|:-----|
| **产品形态** | 本地服务 + 浏览器访问（FastAPI 后端，桌面壳已移除、保留插槽） |
| **运行时** | Node.js 22.12+（`.nvmrc` 22）、Python 3.10+ |
| **目标用户** | 开发工程师、运维人员、SRE |
| **核心场景** | 大型日志文件分析、错误追踪、性能优化 |
| **竞争优势** | mmap 索引、DOM 虚拟滚动、多引擎搜索 |

- **后端**：Python 3.10+ | FastAPI | mmap | ripgrep
- **前端**：React 19 | TypeScript | Vite | Tailwind CSS 4 | react-virtuoso
- **测试**：pytest | Playwright(e2e) | npm

## 新会话启动

```
1. 阅读本文件（AGENTS.md）          → 概况、规则、架构地图、导航
2. 运行 openspec-cn list --json    → 当前活跃变更与进度
3. 按任务类型进入对应深潜文档或代码（见下"导航"）
```

## 开发命令

```bash
npm ci                      # 前端依赖
pip install -e ".[dev]"    # 后端 + 开发依赖（首次）
npm run dev                 # 前端 Vite (port 3000)，代理 /api 与 /ws 到 127.0.0.1:12345
loglayer --no-browser       # 后端本地服务 (port 12345)；自动开浏览器时省略 --no-browser
python -m loglayer.cli --no-browser   # 未安装 console script 时的等价命令（PYTHONPATH=backend）
```

- 前后端是两个独立进程，需各开一个终端。后端端口 `--port`（默认 12345），`--host 0.0.0.0` 可外部访问。
- 生产模式后端从包内 `backend/loglayer/assets/www/` 挂载前端静态文件（源码模式回退 `dist/`）。

## 测试

```bash
python3 -m pytest                # 单测 + 集成（默认排除 e2e）
python3 -m pytest tests/unit/    # 单元测试
npm run coverage                 # 全量覆盖率报告（coverage/lcov.info，2 workers）
npm run coverage:changed         # 改动行覆盖率 >=70%（PR CI 同款，diff-cover）
npm run e2e                      # 推荐：e2e 一键编排（默认 light：19 个文件 / 58 个用例，不含 1.3GB 大文件）
npm run e2e -- --heavy           # 大文件专项（5 个，需 large_test.log，峰值内存高）
npm run e2e -- --setup           # 首次初始化：装 playwright/浏览器/npm 依赖、生成大日志
npm run e2e -- --reuse           # 复用已在跑的 backend(12345)+vite(3000)，跳过杀进程/重启
npm run e2e:env                  # 仅环境自检（依赖/内存/端口）
```

- **e2e 默认被排除**：`tests/conftest.py` 用 `collect_ignore` 忽略，需显式指定目录。
- **服务生命周期**：conftest 默认**强制杀掉**占用 12345/3000 的既有进程再启动（保证测最新代码）；设 `LOGLAYER_E2E_REUSE=1` 或 `--reuse` 才复用已在跑的实例（快，但需自行保证服务代码为最新）。**不会**自动复用已在跑的实例。
- **WSL 下不要复用 Windows backend 跑 e2e**：测试用例的临时日志位于 WSL `/tmp`，Windows 进程无法访问，会表现为大量“打开文件/找元素”超时（非代码回归）。e2e 必须使用与 pytest/Playwright 同一环境的 backend。`npm run e2e:env` 会请求 12345 的 `/api/platform` 校验平台，跨平台占用会直接 exit 2；请先停止 Windows backend。
- e2e 前置：`pip install -e ".[dev]" && python -m playwright install chromium`；大日志 `tests/logs/large_test.log`（1.3GB，gitignored）不存在时 heavy 测试被 skip，用 `python tests/benchmarks/gen_big_file.py` 生成。
- **大文件测试（heavy）内存要求高**：backend 索引 1.3GB 峰值 2.4GB+ 内存，WSL2 内存 <8GB 时可能被 OOM 杀死（表现为页面 crash / 连接被拒）。建议 `~/.wslconfig` 配 `memory=12GB`；`npm run e2e:env` 会检测并提示。
- 测试直接 `from loglayer.bridge import ...`，通过 `sys.path` 注入 `backend/`（tests/conftest.py、部分单测自行 insert）。
- **搜索/测试依赖自带 ripgrep 二进制**（`bin/<platform>/rg`，conftest `rg_path` fixture），勿依赖系统 `rg`，勿删除 `bin/` 目录。

## 构建 / 类型检查 / 质量门槛

```bash
npm run build        # tsc && vite build
npx tsc --noEmit     # 仅类型检查
npm run lint         # ESLint（前端，error=0 门槛）
npm run format       # Prettier 自动格式化（前端）
npm run format:check # Prettier 检查（前端）
ruff check backend tests   # ruff 检查（后端，error=0 门槛）
```

- tsconfig 的 `exclude` 包含 `**/*.spec.ts`、`**/*.test.ts`，测试文件不做类型检查。
- 前端别名 `@/*` → `frontend/src/*`（tsconfig 与 vite 同时配置）。
- **lint 门槛策略**：error 级必须为 0；存量 warning/ignore 规则按模块渐进收敛，新改动不得引入 error。
- **CI**：`.github/workflows/ci.yml` 在推送 main/dev 与 PR 时运行后端 pytest + ruff、前端 tsc + eslint + prettier + vitest + build、Windows/Linux 平台 wheel 构建与冒烟，以及 manylinux2014（CentOS 7 glibc）兼容性验证。本地全绿后再推送。
- **版本同步**：`package.json`、`package-lock.json`、`backend/loglayer/__init__.py` 的 `__version__`、README badge 与 AGENTS 当前版本必须一致（当前 0.4.0）；用 `python tools/release.py --check` 校验，`python tools/release.py --version X.Y.Z` 一次同步（先加 `--dry-run` 可预览）；`pyproject.toml` 动态读取后端版本。
- **发布节奏**：合并到 main 不触发发版；仅在里程碑（如 0.2.0）统一发版，日常改动先累积。发版前执行版本同步、`npm run changelog`（或 `changelog:unreleased`）、`python tools/build_release.py` 冒烟，并确认 CI/E2E 全绿后再打 tag `vX.Y.Z`。
- **CHANGELOG**：`npm run changelog`（git-cliff 全量）/ `npm run changelog:unreleased`（仅未发布改动）；发布打 tag 后重新生成。
- 打包/发布：`python tools/build_release.py` 按当前平台生成 wheel（Linux manylinux_2_17 / Windows win_amd64）并做安装+浏览器冒烟；`python tools/build_offline_bundle.py` 生成 CentOS 7 离线包；tag `v*` 触发 PyPI + GHCR 发布。

## 架构地图（粗略快照，细节以代码为准）

```
              ┌────────────────── 浏览器 ─────────────────────────────┐
              │                                                      │
  backend      │            frontend                                 │
┌──────────────▼──┐        ┌───────────────▼───────────────────────┐  │
│ bridge/ 包     │  REST   │ bridge_client.ts (API/WS 客户端)      │  │
│ file_bridge.py │────────▶│ App.tsx ── hooks/ ── components/      │  │
│ FileBridge      │  ◀─────│   └─ LogViewer.tsx (DOM 虚拟滚动)     │  │
│ LogSession      │   WS   │   └─ SearchPanel / LayersPanel 等      │  │
│ workers 缓存    │        │   └─ rendering/ 前端渲染器注册表      │  │
└────────┬─────────┘        │   └─ store/ searchStore (per-tab)      │  │
         │                  └────────────────────────────────────────┘  │
         ▼                                                            │
┌────────────────────┐                                               │
│ loglayer/ 图层引擎  │  数据层 sync_layers()（FILTER/TRANSFORM 后端）  │
│ core → registry →  │  视觉层由前端渲染器接管（HIGHLIGHT/ROWTINT/    │
│ builtin/ 内置图层   │  LEVEL 在前端计算 segments/rowStyle）           │
├────────────────────┤                                               │
│ plugins/ 插件       │                                               │
└────────────────────┘                                               │
```

- **后端核心**：`backend/loglayer/` 包：`bridge/`（`file_bridge.py` FileBridge 主类、`workers.py` Worker、`session.py` LogSession、`utils.py` 路径工具、`search_matching.py` 搜索匹配）、`cli.py`（FastAPI REST/WS 端点与命令行入口）、`core.py`/`registry.py`/`builtin/`（图层引擎）、`cache_store.py`/`cache_keys.py`（缓存）；`assets/` 为构建生成的前端与 rg 资源。
- **前端核心**：`frontend/src/App.tsx`（编排层，~1160 行：hooks 调用/状态/信号绑定）、`components/layout/`（布局子组件：`SidebarView` 侧栏+视图切换、`InspectorDock` 右侧检视、`AppOverlays` 浮层）、`hooks/useFileActions.ts`（文件打开编排）、`hooks/useCommands.ts`（命令面板）、`bridge_client.ts`、`components/LogViewer.tsx`（DOM 虚拟滚动，性能关键）、`rendering/`（渲染器注册表 `registry.ts` + 规则引擎 `ruleEngine.ts`，前端计算图层高亮/行样式）、`store/searchStore.ts`（zustand per-tab 搜索状态：词/配置/rank 按 panelId 独立）、`hooks/`。
- **图层系统（重构后）**：数据层（FILTER/TRANSFORM）仍在后端 `sync_layers()` 管线；**渲染层（HIGHLIGHT/ROWTINT/LEVEL）执行移到前端**——后端只下发图层配置，前端渲染器按配置计算 segments/rowStyle（`renderWithIsolation` 错误隔离，坏渲染器仅失效该层不白屏）。新增渲染层照 `LAYER_DEV_GUIDE.md` 实现渲染器并注册 `frontend/src/rendering/registry.ts`；后端 registry 保留元数据（type/ui_schema/engine）供配置表单。
- **per-tab 搜索**：搜索词/配置/rank 存 `searchStore`（key=panelId），切 tab 自动恢复；后端 `LogSession` 保持 per-file 权威，搜索缓存命中跳过 rg 扫描（`cache_store.py`）。
- **搜索高亮**：前端对可见行按 per-tab 词即时计算（memoize by content+query），后端不再逐行下发高亮。
- **书签**：数据在后端（KV 持久化行号列表），视觉在前端（`bookmarks` 数据驱动 ★/● 标记与行背景）。
- **可观测**：`/api/diagnostics` 返回缓存 hit/miss 统计 + 各文件管线阶段耗时；前端 Ctrl+Shift+D 打开 Debug overlay。
- **会话持久化**：`.loglayer/`（gitignored）存工作区配置。
- **端口**：后端默认 12345（占用时 CLI 自动选空闲端口）、vite 3000；e2e 默认重启服务，仅 `--reuse`/`LOGLAYER_E2E_REUSE=1` 复用已在跑的实例。

## 关键接口

### REST API（backend/loglayer/cli.py）
```
POST /api/open_file              # 打开文件
POST /api/close_file             # 关闭文件
POST /api/sync_all               # 全量同步
POST /api/sync_layers            # 数据层图层
POST /api/sync_decorations       # 视觉层图层
GET  /api/read_processed_lines   # 读取处理后的行范围
POST /api/search_ripgrep         # ripgrep 搜索
POST /api/toggle_bookmark        # 书签开关
GET  /api/log_level_stats        # 级别统计
POST /api/export_logs            # 导出日志
GET  /api/platform               # 平台信息
GET  /api/get_layer_registry     # 图层注册表
...（完整清单见 backend/loglayer/cli.py 的 @app 装饰器）
```

### WebSocket 信号（/ws）
```
fileLoaded          # 文件加载完成 (file_id, uri)
pipelineFinished    # 图层处理完成 (file_id, indices_len, matches_len)
statsFinished       # 统计完成 (file_id, stats)
operationProgress   # 操作进度 (file_id, op, progress)
```

## 已知限制

| 限制 | 描述 | 规避方案 |
|:-----|:-----|:---------|
| 大文件滚动 | 1000万行以上需要滚动缩放 | 使用 `useScrollScaling` |
| 内存占用 | 常驻行偏移索引随行数增长 | 虚拟滚动 + 按需加载 |
| 搜索精度 | ripgrep 正则 | 纯 Python 正则备选 |

## 开发主流程（Specification-Driven + ATDD，本项目固定工作流）

```
需求 → OpenSpec(规格对齐) → ATDD(验收测试) → Oh-My-OpenCode(多Agent实现) → OpenCode(执行) → 验证
  ↑____________________________________反馈循环______________________________________↓
```

- 本仓库强制"先写规格再写代码、先写验收测试再实现"：任何功能/修复都从 OpenSpec 变更开始，禁止未经变更直接写实现。
- 每步产出与上一步对齐，验证不通过则回到对应阶段（反馈循环），不跳过 ATDD 直接实现。

### OpenSpec 变更

- 开发以 OpenSpec 变更驱动：`openspec/` 下 `changes/<name>/`（proposal/design/specs/tasks）与 `specs/`（归档后的能力规范）。
- 使用 `openspec-cn` CLI + `.opencode/commands/opsx-*.md` 命令 / `.opencode/skills/openspec-*` 技能。典型链路：`/opsx-new` → `/opsx-continue`（产出物）→ `/opsx-apply`（实现）→ `/opsx-verify` → `/opsx-archive`。
- 变更名 kebab-case；用 `openspec-cn status --change <name> --json` 与 `openspec-cn instructions apply --change <name> --json` 获取产出物路径与指令，勿假设文件位置。
- 实现中每完成一个 task 立即更新其 checkbox；任务模糊或遇到阻塞时暂停询问，不要猜。

### ATDD 验收循环（specs 产出后、实现前必须走完）

```
spec 的 AC 验收条件(WHEN-THEN Scenarios) → 编写验收测试 → 运行(红) → AI 实现代码 → 运行(绿) → 重构
```

- **验收条件来源**：`changes/<name>/specs/<capability>/spec.md` 中每个 Requirement 的 `WHEN…/THEN…/AND…` Scenario 即 AC，逐条落到测试断言，验收测试必须能追溯到 AC。
- **先红后绿**：先写验收测试并运行确认失败（红），再写实现让其通过（绿），最后重构；不得先实现后补测试。
- **验收测试归属**：纯后端/算法逻辑放 `tests/unit/`（如 `test_<capability>.py`）；跨前后端/UI 交互放 `tests/e2e/`（需起前后端，见上"测试"）；Bug 修复的最小复现放 `tests/repro/`。多 Agent 实现时（Oh-My-OpenCode）每个子 Agent 以各自的验收测试为完成标准。
- 未过验收测试的实现不算完成；`/opsx-verify` 前先确认全部验收测试为绿。

## AI 开发者评估基准（强制）

所有方案、架构、依赖、数据模型、工具链、流程与任务拆解，必须站在 **AI 作为主要开发者** 的立场评估，而不是以人类开发者立场评估。

- **禁止理由**：不得以人类开发难度、编码工作量、学习成本、维护人力或"以后难招人"作为否决/降级方案的理由；分阶段只是交付顺序，不得因此降低最终目标架构。
- **允许的否决标准**：不可验证、不可复现、违反产品/安全/内网约束、明显非长期架构最优，或缺少可自动反馈的验证条件。否决时必须给出证据或明确说明缺少哪种验证能力，不得用"难/复杂/成本高"搪塞。
- **复杂度边界**：复杂方案只要服务于真实需求且可拆解、可测试、可回放即可采用；"AI 写代码快"不能成为无必要复杂的理由，仍需遵守简洁原则（复杂度只在真实需求出现时引入，并保持模块职责唯一）。
- **适用范围**：需求分析、方案选型、OpenSpec proposal/design/tasks、依赖选择、性能优化、重构、风险取舍与代码评审均按此基准论证，任务验收必须包含可自动执行的验证方式。

### AI 开发者的优势（评估时应主动利用）

- **规模化实现与迁移**：批量生成代码、跨语言翻译/绑定、机械化重构、样板与文档同步。
- **强反馈迭代**：借助编译器、类型系统、静态检查、单测/属性测试/fuzz/契约测试/基准快速收敛。
- **并行与穷举探索**：多方案候选、边界条件枚举、测试向量构造、依赖与实现对比、批量实验。
- **自动化工具链**：代码检索、代码生成、批量测试、压测、headless 浏览器验证、迁移与 CI 编排。
- **契约与文档一致性**：从单一 Schema/规格生成多语言类型、校验、文档与测试追踪。
- **可重复的机械验证**：不受疲劳/主观直觉影响地反复运行确定性检查与回归。

### AI 开发者的劣势（方案必须提供补偿机制）

- **上下文有限、跨会话记忆不可靠**：大型混杂文件、全局隐式状态和超长链路容易导致遗漏、误解和语义漂移。
- **隐含约束与长程一致性弱**：团队默契、历史决策、跨模块全局影响容易丢失，局部正确不等于整体正确。
- **"看起来合理"的错误**：可能幻觉 API/依赖、忽略边界条件，或在并发、权限、安全、性能热路径上引入细微缺陷。
- **对真实世界反馈不敏感**：视觉、硬件、跨平台浏览器、真实网络/磁盘/长时间运行行为不能靠猜测，必须依赖可观测数据与自动化验证。
- **倾向过度生成/堆叠抽象**：需要明确的模块边界、简洁原则和验收门禁约束范围。
- **无反馈闭环时定位能力骤降**：错误必须可定位到模块、阶段、数据与请求，否则调参会退化为猜测。

### 评估时必须回答的问题

1. 该方案是否发挥 AI 优势（强类型、生成绑定、自动化测试、批量验证、可并行探索）？
2. 该方案是否补偿 AI 劣势：单一事实源、小模块/局部上下文、强类型契约、固定种子与可注入时钟、确定性回放/故障注入、属性/模糊/契约/headless E2E、自动性能基准、结构化可观测错误、固定工具链与一命令质量入口、模块级 `AGENTS.md`/文档？
3. 该方案在长期架构上是否最优？是否因人类实现难度而放弃更优选择，或因 AI 生成速度快而引入不必要复杂度？
4. 如果否决或降级某个方案，理由是否属于"允许的否决标准"，并有测试、基准、原型或约束证据支撑？

## 持久化边界规范（防止脏数据导致整页崩溃）

搜索历史曾因两个模块用同一 localStorage key 写入不同格式（`string[]` 与对象数组），读取方未校验形状而在渲染期崩溃，最终整页黑屏。所有持久化读写必须遵守：

- **单一所有者**：每个 storage key 只允许一个领域模块写入。key 统一登记在 `frontend/src/utils/storage.ts` 的 `STORAGE_KEYS`，新增 key 必须同时写清所有者模块。
- **禁止直接访问 localStorage**：业务代码只能经 `utils/storage.ts` 的 `readJson` / `writeJson` / `removeKey` / `readString` / `writeString`；ESLint 已限制直接使用 `localStorage`（测试与 storage 模块本身除外）。
- **读取结果视为 unknown**：`JSON.parse` 后必须经过显式 normalize/type guard 才能进入 React state；兼容旧格式时在读取边界迁移并写回，不要在组件渲染处散落 `?.` 兜底。
- **坏数据只丢弃自身**：数组/对象中的非法条目应逐条过滤，不能因一条坏数据让整个会话或整页失效；存储不可用（隐私模式/配额）必须回退默认值，不得在 effect 中抛出。
- **必须有脏数据测试**：每个持久化读取点至少覆盖非法 JSON、非数组/非对象、缺字段、旧版格式四类输入；不要只测正常数据。
- **e2e 不能只跑干净 profile**：浏览器 e2e 默认空 localStorage，无法发现跨会话格式问题；涉及持久化的改动应手工或脚本预置旧版/损坏数据后刷新验证。

## 代码规范

- **Python**：4 空格缩进、snake_case、函数签名带类型标注；REST 用 Pydantic `BaseModel`；异常打 `print(f"[Module] Error: {e}")`。
- **TypeScript**：2 空格、单引号、camelCase；函数式组件 + hooks；避免 `any`（用 `unknown`）；全局状态用 React Context。`tsconfig.json` 已开启 `strict`，不得用非空断言/`any` 绕过 null 检查来掩盖真实边界问题。
- **性能红线**：所有日志渲染必须虚拟化（O(1)）；修改 mmap 索引/渲染路径时注意 CPU/内存影响。
- **UI/UX**：不用 emoji 图标（用 SVG/Lucide）；可点击元素加 `cursor-pointer`；明暗主题均需有对比度。

## Debug 日志规范（健全 + 方便开关）

调试输出要有**统一架构**和**统一开关**，默认关闭、按需开启；主要用于排查问题，不是常驻日志。

- **统一前缀格式**：所有调试输出带 `[Module]` 前缀。后端 `print(f"[Pipeline] ...")`，前端 `console.log('[Search] ...')`——禁止裸输出、禁止事后遗留调试代码。
- **统一开关，勿硬编码**：
  - 后端：读环境变量（沿用现有 `LOGLAYER_ENV` / 新增如 `LOGLAYER_DEBUG=1`），初始化时算一次开关，模块内用条件判断或按需注入，不在每个调用点拼条件。
  - 前端：走构建期开关（vite `define` / `import.meta.env`，如 `VITE_DEBUG`），封装成一个小 logger 工具，不在组件里散写 `console.log`。
- **性能红线**：热路径（渲染循环、mmap 索引、搜索匹配、图层处理）禁止无开关的日志输出；Debug 日志关闭时不得有可测开销（O(1) 判断，不做字符串拼接/格式化）。
- **日志内容有诊断价值**：包含定位所需上下文（file_id、索引/行号、耗时 ms、缓存命中与否），能回答"为什么"而不只是"发生了什么"。
- 已有代码如散落 `console.log`，新增改动时顺手收敛到统一 logger；提交前清除临时调试输出。

- 提交风格：`Feat:` / `Fix:` / `Perf:` / `Refactor:` / `Revert:` 前缀 + 简短描述（多数中文）。主分支 `main`，另有 `dev`。
- Bug 修复应带最小复现（`tests/repro/` 或单测），"无测试不闭环"。

## 导航

- **开发状态 / 进度**：`openspec-cn list --json`（实时查询，无手写进度文档）。
- **变更与决策**：`openspec/`（specs/ 能力规范、changes/ 活跃变更、archive/ 历史归档）。
- **图层/插件开发**：`docs/LAYER_DEV_GUIDE.md`（新增图层时必读）。
- **索引优化**：`docs/INDEXING_OPTIMIZATION.md`（索引性能相关）。
- **历史 ADR**：`docs/TECHNICAL_DECISIONS.md`（冻结，只读）。
- **会话模板**：`.opencode/commands/session-template.md`。
- 代码查询优先使用 codegraph（`codegraph_explore` MCP / `codegraph explore` CLI）以减少文件读取；本仓库已建 `.codegraph/` 索引（gitignored）。**WSL 环境使用前先 `codegraph sync`**（见"规则"）。


## 规则

- **代码理解优先用 codegraph（而非 grep/逐文件读）**：本仓库已建 `.codegraph/` 索引，`codegraph_explore` MCP / `codegraph explore` CLI 一次调用即返回相关符号源码 + 调用路径 + 影响面，比 grep 更准且省 token。**WSL 环境下（仓库位于 `/mnt/d/...` drvfs 挂载）文件监听（inotify）不可靠，codegraph 索引不会自动同步改动——使用前必须先跑 `codegraph sync` 更新索引**，否则可能读到陈旧代码。索引滞后写入约 1s；若工具返回 staleness 提示，按提示对列出的文件改用 Read 确认。
- **简洁原则（最合适的代码，不过度设计）**：用最直接、最合适的代码实现对应功能，禁止过度设计与提前抽象（不预留"以后可能用到"的参数/配置层/间接层）。函数与模块职责唯一——一个函数只做一件事，一个模块只管一个领域；发现上帝函数/上帝模块（如超长函数、多职责大类）时，改动应顺手按职责拆分，而不是继续往里堆。复杂度只有在真实需求出现时才引入。
- **代码简化技能调用时机**：以下场景主动调用 `代码简化` 技能（skill）执行简化重构，无需用户显式要求：
  - `/opsx-apply` 实现中进入 ATDD"重构"阶段（验收测试已绿）且实现偏重/嵌套深/函数过长时；
  - `/grill-me`、`/grilling` 或对抗式评审指出过度设计、职责混杂时；
  - code review 发现可读性/复杂度问题、合并引入重复逻辑时。
  - **不调用**：性能热路径（mmap 索引、渲染循环、搜索匹配）除非确认无性能回退；代码已清晰时不为简化而简化。范围默认限本次任务改动的文件。
- **拼好码策略（能复用绝不自研）**：开发新能力时优先采用成熟开源实现，禁止自造轮子。
  - **关键方案落地前必须先调研成熟方案**（库/框架/参考实现），写入 OpenSpec 的 proposal/design；只有确认没有合适开源方案时才允许自研，并说明理由。
  - 已有成熟依赖优先复用：前端 UI 组件（radix-ui、dockview、cmdk、sonner、lucide-react、react-virtuoso、zustand）、后端（fastapi、pydantic、cachetools、websockets）等；能在这些依赖上实现的，不新写组件/工具函数。
  - 新增依赖需为成熟、维护活跃的项目（stars/发布频率/社区使用量）；不确定时先调研（librarian / GitHub / pypi-npm 检索）再定，避免引入低质量或已废弃包。
  - 自研只允许出现在"开源方案确实不满足需求"的差异点上，且自研部分要有验收测试覆盖，降低自研代码出 BUG 的概率。
  - 例：虚拟滚动用 react-virtuoso、分屏用 dockview、命令面板用 cmdk、状态用 zustand、LRU 缓存用 cachetools——已有先例，优先沿用。
- **第一性原理（问题本源优先）**：分析问题必须先回到本源——从真实调用链/数据流/代码路径推导根因，禁止凭表面现象、历史经验或"先试一下"的猜测式随机修补。Bug 修复前先给出"为什么会这样"的证据链（复现步骤/日志/调用栈），修复后用最小复现（`tests/repro/` 或单测）验证根因确实消除——"无测试不闭环"。规格/需求分析同理：拆解本质诉求，而非照搬表面描述；`/opsx-explore` 阶段就用第一性原理对齐问题本源。
- **对抗式评审（先假设自己错了）**：评审（自审、代码/规格/验收评审）默认立场是"当前方案可能是错的"，主动寻找漏洞而非确认结论。从反面攻击自己的方案：边界条件、空值、并发竞态、热路径性能（O(1) 红线）、数据一致性、错误路径、WSL/Windows 路径差异等。可借助 `/grill-me`、`/grilling` 或 openspec verify 阶段做对抗性质疑；被质疑时不得以"惯例如此"搪塞，须用代码/测试/数据证据回应。重大架构/性能决策落地前先做一次对抗式评审（可咨询 oracle），再进入实现。
- 如果自行测试、验证、分析有问题，告诉用户手动测试，并给出测试方法。如果自测卡住需要解决很多疑难问题，如实告诉用户，由用户帮忙解决。
