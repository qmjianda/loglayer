# AGENTS.md - LogLayer Agent Guidelines

高性能日志分析工具（React 前端 + Rust 原生本地宿主，浏览器访问）。代码注释与文档多为中文。

## 项目概况

| 维度 | 描述 |
|:-----|:-----|
| **产品形态** | 本地单二进制宿主 + 浏览器 UI（Rust/Axum 服务，内嵌前端静态资源；桌面壳已移除、保留插槽） |
| **运行时** | Node.js 22.12+（`.nvmrc` 22）、Rust stable（`crates/loglayer-*`） |
| **目标用户** | 开发工程师、运维人员、SRE |
| **核心场景** | 大型日志文件分析、错误追踪、性能优化 |
| **竞争优势** | 稀疏块行目录、自适应行位图、Rayon 并行、DOM 虚拟滚动、查询结果 LRU 缓存 |

- **后端/引擎**：Rust（Tokio、Axum、Rayon、memmap2、encoding_rs、chardetng、regex、flate2、chrono）
- **前端**：React 19 | TypeScript | Vite | Tailwind CSS 4 | react-virtuoso | dockview | zustand
- **测试**：cargo test | pytest + Playwright（e2e）| Vitest | npm
- **旧实现**：Python/FastAPI 后端、ripgrep 二进制依赖、SQLite 派生缓存已移除（仍可从 git 历史查看）。

## 新会话启动

```
1. 阅读本文件（AGENTS.md）          → 概况、规则、架构地图、导航
2. 运行 openspec-cn list --json    → 当前活跃变更与进度
3. 按任务类型进入对应深潜文档或代码（见下"导航"）
```

## 开发命令

```bash
npm ci                              # 前端依赖
npm run build                       # tsc + vite build（输出 dist/）
cargo run -p loglayer-local -- --no-browser --port 12345   # 原生宿主（开发）
npm run dev                         # 前端 Vite (port 3000)，代理 /api 与 /ws 到 127.0.0.1:12345
cargo build --release -p loglayer-local --features embed-frontend  # 内嵌前端单二进制
node scripts/smoke.mjs target/release/loglayer                      # 二进制冒烟
bash scripts/build-release.sh       # 构建前端 + release 二进制 + 冒烟（输出 dist_release/）
```

- 前后端开发时是两个独立进程，各开一个终端。宿主端口 `--port`（默认 12345），`--host 0.0.0.0` 可外部访问。
- 生产单二进制使用 `--features embed-frontend`，从构建时 `dist/` 生成 `EMBEDDED_FILES`（`crates/loglayer-local/build.rs`）；未启用该 feature 时优先从 `LOGLAYER_WEB_DIR`/`dist/`/`frontend/dist/` 或可执行文件旁 `www`/`dist` 加载。
- 访问控制 CLI：`--token`（或 `LOGLAYER_TOKEN`）、`--read-only`（`LOGLAYER_READ_ONLY=1`）、可重复 `--allowed-root`（`LOGLAYER_ALLOWED_ROOTS`）；非回环 host 未显式 token 时自动生成并打印 `?token=` URL。实现位于 `crates/loglayer-local/src/access.rs` 与 `access_middleware`。

## 测试

```bash
cargo test --workspace          # Rust 引擎/宿主/访问控制单测（CI 必跑）
npm test                        # Vitest 前端组件/规则测试
npm run coverage                # 前端覆盖率报告（coverage/lcov.info，2 workers）
npm run coverage:changed        # 改动行覆盖率 >=70%（PR CI 同款，diff-cover）
npm run e2e                     # light E2E 一键编排（构建 Rust debug 宿主 + Vite + Playwright）
npm run e2e -- --heavy          # 1.3GB 大文件专项（5 个 heavy 用例，需 large_test.log）
npm run e2e -- --setup          # 首次初始化：装 pytest/playwright/浏览器/npm 依赖、生成大日志
npm run e2e -- --reuse          # 复用已在跑的宿主(12345)+vite(3000)，跳过杀进程/重启
npm run e2e:env                 # 仅环境自检（依赖/内存/端口）
```

- e2e 测试位于 `tests/e2e/`，通过 pytest + Playwright 驱动浏览器并启动 `target/debug/loglayer`。此前根 `tests/conftest.py` 与 Python 单测/集成测试已移除。
- **服务生命周期**：`tests/e2e/conftest.py` 默认构建 `loglayer-local` 并**强制杀掉**占用 12345/3000 的既有进程再启动（保证测最新代码）；设 `LOGLAYER_E2E_REUSE=1` 或 `--reuse` 才复用已在跑实例。**不会**自动复用已在跑的实例。
- **WSL 下不要复用 Windows 宿主跑 e2e**：测试用例临时日志位于 WSL `/tmp`，Windows 进程无法访问，会表现为大量“打开文件/找元素”超时（非代码回归）。`npm run e2e:env` 会请求 12345 的 `/api/platform` 校验平台，跨平台占用会直接 exit 2；请先停止 Windows 上的 LogLayer。
- e2e 前置：`python3 -m pip install pytest playwright requests && python3 -m playwright install chromium`；大日志 `tests/logs/large_test.log`（1.3GB，gitignored）不存在时 heavy 测试被 skip，用 `python3 scripts/gen_big_file.py tests/logs/large_test.log` 生成。
- **大文件测试（heavy）内存要求高**：WSL2 内存不足可能被 OOM 杀死（表现为页面 crash / 连接被拒）。建议 `~/.wslconfig` 配 `memory=12GB`；`npm run e2e:env` 会检测并提示。
- 后端单测直接在 `crates/loglayer-core` / `crates/loglayer-local` 的 `#[cfg(test)]` 模块中；不依赖系统 `rg` 或 Python 后端。
- `cargo fmt` 需要 rustup component rustfmt；本机若缺失，可按团队环境安装后运行（交付前保持格式一致）。

## 构建 / 类型检查 / 质量门槛

```bash
npm run build        # tsc && vite build
npx tsc --noEmit     # 仅类型检查
npm run lint         # ESLint（前端，error=0 门槛）
npm run format       # Prettier 自动格式化（前端）
npm run format:check # Prettier 检查（前端）
cargo test --workspace
cargo check --workspace
```

- tsconfig 的 `exclude` 包含 `**/*.spec.ts`、`**/*.test.ts`，测试文件不做类型检查。
- 前端别名 `@/*` → `frontend/src/*`（tsconfig 与 vite 同时配置）。
- **lint 门槛策略**：error 级必须为 0；存量 warning/ignore 规则按模块渐进收敛，新改动不得引入 error。
- **CI**：`.github/workflows/ci.yml` 在推送 main/dev 与 PR 时运行 Rust 单测/单二进制冒烟（Ubuntu+Windows）、前端 tsc + eslint + prettier + vitest + build、Docker 构建冒烟、改动行覆盖率；`.github/workflows/e2e.yml` 跑 light E2E；heavy 大文件由 `heavy-e2e.yml` 定时/手动运行。本地全绿后再推送。
- **版本同步**：`package.json`、`package-lock.json`、`Cargo.toml` 的 `[workspace.package].version`、`Cargo.lock` 三个 `loglayer-*` 包、README badge 与 AGENTS 当前版本（当前 0.4.0）必须一致；用 `python3 tools/release.py --check` 校验，`python3 tools/release.py --version X.Y.Z` 一次同步（先加 `--dry-run` 可预览）。
- **发布节奏**：合并到 main 不触发发版；仅在里程碑统一发版。发版前执行版本同步、`npm run changelog`（或 `changelog:unreleased`）、`bash scripts/build-release.sh` 冒烟，并确认 CI/E2E 全绿后再打 tag `vX.Y.Z`。
- **CHANGELOG**：`npm run changelog`（git-cliff 全量）/ `npm run changelog:unreleased`（仅未发布改动）；发布打 tag 后重新生成。
- 打包/发布：`.github/workflows/release.yml` 在 tag `v*` 构建 Linux/Windows 内嵌前端单二进制并运行 `scripts/smoke.mjs`，创建 GitHub Release 并推送 `ghcr.io/<owner>/loglayer` Docker 镜像。

## 架构地图（粗略快照，细节以代码为准）

```
              ┌────────────────── 浏览器 ─────────────────────────────┐
              │                                                      │
  crates/      │            frontend                                  │
┌──────────────▼──┐        ┌───────────────▼───────────────────────┐  │
│ loglayer-local  │  REST   │ bridge_client.ts (兼容 REST/WS 客户端) │  │
│ main.rs 路由    │────────▶│ App.tsx ── hooks/ ── components/      │  │
│ state.rs 会话   │  ◀─────│   └─ LogViewer.tsx (DOM 虚拟滚动)      │  │
│ plan_service.rs │   WS   │   └─ SearchPanel / LayersPanel 等      │  │
│ watch.rs 监视   │        │   └─ rendering/ 前端渲染器注册表       │  │
│ cache.rs  LRU   │        │   └─ store/ searchStore (per-tab)      │  │
│ access.rs 安全  │        └────────────────────────────────────────┘  │
└────────┬────────┘                                                      │
         │  使用                                                            │
         ▼                                                                  │
┌──────────────────────────────────────────────────────────────────────┐  │
│ crates/loglayer-core：source（mmap/内存源/编码/稀疏行目录）→ layers/search │
│ （并行扫描 + 条件匹配）→ bitmap → plan（PlanResult）→ render（style_token）│
│ + time/json_data/compressed/cancel/anchor/parallel                     │
├──────────────────────────────────────────────────────────────────────┤
│ crates/loglayer-protocol：SourceId/SourceVersion/ContentAnchor/RpcError │  │
│ 等共享协议基础类型（团队工作流扩展缝；团队功能未实现）                   │  │
└──────────────────────────────────────────────────────────────────────┘  │
```

- **Rust 引擎核心（`crates/loglayer-core`）**：`source.rs`（mmap、`SourceFile`、`LineIndex` 稀疏检查点约 1MiB、`LineIndex::extend` 增量追加、`chunk_ranges_from`）、`encoding.rs`、`compressed.rs`（gzip 受管解压）、`layers.rs`（过滤/时间/级别/区间/JSON/替换条件与并行扫描）、`search.rs`（字节/文本/正则/大小写/全词匹配与并行搜索位图）、`bitmap.rs`（稀疏/稠密自适应 `LineBitmap`、rank/select、and/or/not、prefix、chunk 拼装）、`plan.rs`（`PlanResult`、`compute_plan`、`extend_plan_append`）、`time.rs`、`json_data.rs`、`cancel.rs`（`CancelToken`）。
- **原生本地宿主（`crates/loglayer-local`）**：`main.rs`（Axum REST/WS 兼容接口、静态资源/内嵌资源服务、CLI 与访问控制中间件，仍保留旧兼容路由）、`host.rs`（单写者 `WorkspaceHost` 命令循环：校验/准备→actor 原子提交、`workspace_revision`/事件 `sequence`、过期结果丢弃、取消与进度事件、快照不含绝对路径）、`rpc.rs`（`/rpc` 类型化 WebSocket RPC 服务、重连快照、订阅过滤与事件重同步）、`state.rs`（`AppState`、`Session`、工作区 JSON 持久化、书签、缓存键）、`plan_service.rs`（旧 REST 路径的后台并行计算、取消、版本栅栏提交、事件）、`watch.rs`（锁外刷新 + 增量追加/重建/提交栅栏）、`cache.rs`（字节预算 LRU）、`access.rs`（token/只读/允许根目录）、`build.rs`（`embed-frontend` 生成内嵌静态资源表）、`registry.json`/`widgets.json`（图层与 widget 元数据）。
- **共享协议基础（`crates/loglayer-protocol`）**：`SourceId`/`SourceVersion`（含 cutoff 字段）、`ContentAnchor`、`EvidenceExcerpt`、`Principal`、`RevisionEnvelope`、`RpcError`/`RpcErrorCode` 与单一 RPC 信封类型（`ClientMessage`/`ServerMessage`/`RpcCommand`/`RpcResult`/`RpcEventKind`/`WorkspaceSnapshot`）；由 `ts-rs` 生成到 `frontend/src/generated/`，用 `npm run protocol:generate` 更新、`npm run protocol:check`（或 `bash scripts/check-protocol-types.sh`）校验无漂移。
- **前端核心**：`frontend/src/App.tsx`（编排层：hooks 调用/状态/信号绑定）、`components/layout/`（SidebarView/InspectorDock/AppOverlays）、`hooks/useFileActions.ts`、`hooks/useCommands.ts`、`bridge_client.ts`（已切换为类型化 RPC 适配：单一 `rpc/client.ts` 静态导入、无 REST/WS/二次 JSON 载荷；保留现有 hooks 的信号/函数外表面）、`rpc/client.ts`（生成类型化 RPC 客户端：连接中断/协议错误/业务错误/取消/过期分类、自动重连、取消与订阅）、`store/workspaceProjection.ts`（服务端快照+事件单一投影：sequence/revision 过滤、重连快照替换；已接入桥接事件流，hooks 局部状态迁移仍待 4.2 收尾）、`components/LogViewer.tsx`（DOM 虚拟滚动，性能关键）、`rendering/`（渲染器注册表 `registry.ts` + 规则引擎 `ruleEngine.ts`）、`store/searchStore.ts`（per-tab 搜索状态）、`utils/storage.ts`（localStorage 唯一入口）。生成目录 `frontend/src/generated/` 不参与 Prettier/ESLint 格式化，由协议校验脚本约束。
- **图层系统**：数据层（FILTER/LEVEL/RANGE/JSON_FIELD/TIME/RELATIVE_TIME/TRANSFORM/REPLACE）在 Rust `compute_plan` 管线；渲染层（HIGHLIGHT/ROWTINT/LEVEL/JSON_STRUCTURED/JSON_FIELD_HIGHLIGHT）由核心 `render` 对可见行计算主题无关 `style_token` 段/行样式，`read_visible_lines` 返回，前端 `rendering/styleToken.ts` 仅映射主题 CSS（旧本地渲染器仅作无 segments 回退与单测基线）。
- **per-tab 搜索**：搜索词/配置/rank 存 `searchStore`（key=panelId），切 tab 自动恢复；后端每文件维护当前 `PlanResult`，结果缓存键含源版本/计划哈希/引擎版本。
- **书签**：后端工作区 KV 持久化行号+注释；前端渲染标记。
- **可观测**：`/api/diagnostics` 返回 `cache_stats`（缓存命中/计算次数）与 sessions；前端 `Ctrl/Cmd+Shift+D` 打开 Debug overlay。
- **会话持久化**：`.loglayer/workspace.json`（旧 `cache.db`/`workspace.db` 不再读写）；`.loglayer/decompressed/` 存放 gz 解压材料。
- **端口**：宿主默认 12345、vite 3000；e2e 默认重启服务，仅 `--reuse`/`LOGLAYER_E2E_REUSE=1` 复用已在跑的实例。

## 关键接口

### REST API（`crates/loglayer-local/src/main.rs`）

```
POST /api/open_file              # 打开文件（支持 encoding）
POST /api/close_file             # 关闭文件（取消在途任务，移除会话）
GET  /api/open_files             # 已打开文件
POST /api/set_file_encoding      # 切换编码并重算计划
GET  /api/file_info              # 文件元数据/编码/JSON 采样
POST /api/sync_all               # 全量应用图层+搜索（后台并行 + 版本栅栏 + 结果缓存）
POST /api/sync_layers            # 数据层图层（兼容别名）
POST /api/sync_decorations       # 视觉层图层
POST /api/search_ripgrep         # 搜索（兼容入口）
GET  /api/read_processed_lines   # 读取可见行窗口（session_id/revision 校验）
POST /api/get_lines_by_indices   # 按物理行号取预览
GET  /api/get_search_match_index | /api/get_nearest_search_rank | /api/get_search_matches_range | /api/get_search_results_page
GET  /api/physical_to_visual_index
POST /api/toggle_bookmark | /api/clear_bookmarks | /api/update_bookmark_comment
GET  /api/get_bookmarks | /api/get_nearest_bookmark_index
POST /api/check_file_watch       # 文件监视刷新
GET  /api/log_level_stats
POST /api/export_visible_content | /api/export_logs
POST /api/search_workspace
GET  /api/get_layer_registry | /api/get_ui_widgets | /api/get_widget_data
POST /api/reload_plugins
GET  /api/diagnostics
POST /api/ready | /api/cli/open_paths
GET  /api/platform | /api/version | /api/has_native_dialogs | /api/encodings
GET/POST /api/cache_config, POST /api/cache/clear
GET/POST /api/worker_config
GET/POST/PUT /api/workspace/state | /api/workspace/files | /api/workspace/files/remove
POST /api/save_workspace_config, GET /api/load_workspace_config
GET/POST /api/list_directory, GET /api/list_logs_in_folder
```

### WebSocket 信号（`/ws`）

```
fileLoaded          # 文件加载/编码切换 (file_id, metadata JSON string)
pipelineFinished    # 计划提交完成 (file_id, visible_len, match_count)
fileWatchUpdated    # 监视状态 (status object)
operationStatusChanged / operationError
```

## 已知限制 / 待办

| 限制 | 描述 | 跟进 |
|:-----|:-----|:-----|
| 1.3GB 正式门禁 | 已记录 1.3GB 基准并接入 `perf_gate`/heavy workflow；本机 heavy E2E 仍需大日志与足够内存 | OpenSpec 任务 5.4/6.5 |
| 兼容路由清理 | `/api/*` 与 `/ws` 仅保留给旧 E2E/脚本兼容，前端已全部走 `/rpc` | 任务 6.2 |
| 前端状态层迁移 | 主 UI 已通过类型化 RPC 客户端通信并实时写入快照投影 store；各 hooks 手写请求序号/保存哈希与局部状态尚未完全收敛，旧 REST/WS 兼容路由待删除 | 任务 4.2/6.2 |
| 团队扩展 | 仅保留协议类型/边界，无团队数据库/CRDT/认证 | 由 `add-team-log-investigation-workflow` 后续推进 |
| 流式导出 | 导出当前一次性生成完整字符串 | 任务 2.13 |
| 大文件滚动 | 1000 万行以上需要滚动缩放 | 前端 `useScrollScaling` |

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
- **验收测试归属**：Rust 引擎/宿主算法逻辑放对应 crate 的 `#[cfg(test)]` 单测（如 `crates/loglayer-core/src/bitmap.rs` / `plan.rs`、`crates/loglayer-local/src/watch.rs`）；跨前后端/UI 交互放 `tests/e2e/`（需起 Rust 宿主 + Vite，见"测试"）；Bug 修复的最小复现放对应模块测试或 `tests/repro/`（如后续需要）。多 Agent 实现时（Oh-My-OpenCode）每个子 Agent 以各自的验收测试为完成标准。
- 未过验收测试的实现不算完成；`/opsx-verify` 前先确认全部验收测试为绿。

## 持久化边界规范（防止脏数据导致整页崩溃）

搜索历史曾因两个模块用同一 localStorage key 写入不同格式（`string[]` 与对象数组），读取方未校验形状而在渲染期崩溃，最终整页黑屏。所有持久化读写必须遵守：

- **单一所有者**：每个 storage key 只允许一个领域模块写入。key 统一登记在 `frontend/src/utils/storage.ts` 的 `STORAGE_KEYS`，新增 key 必须同时写清所有者模块。
- **禁止直接访问 localStorage**：业务代码只能经 `utils/storage.ts` 的 `readJson` / `writeJson` / `removeKey` / `readString` / `writeString`；ESLint 已限制直接使用 `localStorage`（测试与 storage 模块本身除外）。
- **读取结果视为 unknown**：`JSON.parse` 后必须经过显式 normalize/type guard 才能进入 React state；兼容旧格式时在读取边界迁移并写回，不要在组件渲染处散落 `?.` 兜底。
- **坏数据只丢弃自身**：数组/对象中的非法条目应逐条过滤，不能因一条坏数据让整个会话或整页失效；存储不可用（隐私模式/配额）必须回退默认值，不得在 effect 中抛出。
- **必须有脏数据测试**：每个持久化读取点至少覆盖非法 JSON、非数组/非对象、缺字段、旧版格式四类输入；不要只测正常数据。
- **e2e 不能只跑干净 profile**：浏览器 e2e 默认空 localStorage，无法发现跨会话格式问题；涉及持久化的改动应手工或脚本预置旧版/损坏数据后刷新验证。
- 服务端工作区文档 `.loglayer/workspace.json` 同样遵循损坏隔离/备份/回退（`AppState::load_doc`），不要在前端保存第二份业务副本或竞争写文件。

## 代码规范

- **Rust**：4 空格、snake_case、类型清晰；核心函数保持纯计算/不依赖全局状态；错误使用 `CoreError` 枚举，不在热路径 panic；跨线程/异步提交必须带版本/任务栅栏；新页面/模块避免上帝文件（职责单一，过大拆分模块）。
- **TypeScript**：2 空格、单引号、camelCase；函数式组件 + hooks；避免 `any`（用 `unknown`）；全局状态用 React Context / zustand（per-tab 用 store）；`tsconfig.json` 已开启 `strict`，不得用非空断言/`any` 绕过 null 检查来掩盖真实边界问题。
- **性能红线**：所有日志渲染必须虚拟化（O(1)）；修改索引/检索/渲染路径时注意 CPU/内存影响（结果用自适应位图，不新增随行数线性增长的全量偏移数组；热路径不做整文件复制或全量字符串拼接）。
- **UI/UX**：不用 emoji 图标（用 SVG/Lucide）；可点击元素加 `cursor-pointer`；明暗主题均需有对比度。
- **安全边界**：访问控制（token/只读/允许根目录）在宿主侧统一实施；路径 API 走真实路径白名单解析；不要把令牌写日志或持久化到 localStorage。

## Debug 日志规范（健全 + 方便开关）

调试输出要有**统一架构**和**统一开关**，默认关闭、按需开启；主要用于排查问题，不是常驻日志。

- **统一前缀格式**：所有调试输出带 `[Module]` 前缀。后端 `eprintln!("[Pipeline] ...")` 或现有 `eprintln!`/`println!`（错误路径如 `[OpenFile]`、`[Watch]`），前端 `logger.debug('[Search] ...')`——禁止裸输出、禁止事后遗留调试代码。
- **统一开关，勿硬编码**：
  - 后端：读环境变量（如 `LOGLAYER_DEBUG=1`；错误日志按现有模块前缀输出），初始化时算一次开关，模块内用条件判断或按需注入，不在每个调用点拼条件。
  - 前端：走构建期开关（vite `define` / `import.meta.env`，如 `VITE_DEBUG`），封装成一个小 logger 工具，不在组件里散写 `console.log`。
- **性能红线**：热路径（渲染循环、mmap/稀疏索引扫描、搜索匹配、图层处理）禁止无开关的日志输出；Debug 日志关闭时不得有可测开销（O(1) 判断，不做字符串拼接/格式化）。
- **日志内容有诊断价值**：包含定位所需上下文（file_id、索引/行号、耗时 ms、缓存命中与否），能回答"为什么"而不只是"发生了什么"。
- 已有代码如散落 `console.log`，新增改动时顺手收敛到统一 logger；提交前清除临时调试输出。

- 提交风格：`Feat:` / `Fix:` / `Perf:` / `Refactor:` / `Revert:` / `Docs:` 前缀 + 简短描述（多数中文）。主分支 `main`，另有 `dev`。
- Bug 修复应带最小复现（对应模块单测或 `tests/repro/`），"无测试不闭环"。

## 导航

- **开发状态 / 进度**：`openspec-cn list --json`（实时查询，无手写进度文档）；当前重写变更 `openspec/changes/rewrite-local-engine-preserve-ui/`。
- **变更与决策**：`openspec/`（specs/ 能力规范、changes/ 活跃变更、archive/ 历史归档）；设计细节见该变更 `design.md`。
- **图层/插件开发**：`docs/LAYER_DEV_GUIDE.md`。
- **索引优化**：`docs/INDEXING_OPTIMIZATION.md`。
- **部署/安全/发布**：`DEPLOY.md`、`docs/BENCHMARKS.md`。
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
  - 已有成熟依赖优先复用：前端 UI 组件（radix-ui、dockview、cmdk、sonner、lucide-react、react-virtuoso、zustand）、后端（axum、tokio、rayon、encoding_rs、memmap2、regex、flate2）等；能在这些依赖上实现的，不新写组件/工具函数。
  - 新增依赖需为成熟、维护活跃的项目（stars/发布频率/社区使用量）；不确定时先调研（librarian / GitHub / crates.io/npm 检索）再定，避免引入低质量或已废弃包。
  - 自研只允许出现在"开源方案确实不满足需求"的差异点上，且自研部分要有验收测试覆盖，降低自研代码出 BUG 的概率。
  - 例：虚拟滚动用 react-virtuoso、分屏用 dockview、命令面板用 cmdk、状态用 zustand；Rust 引擎结果位图/稀疏索引因需要与行号/续接语义深度集成而自研，并有属性/对拍测试。
- **第一性原理（问题本源优先）**：分析问题必须先回到本源——从真实调用链/数据流/代码路径推导根因，禁止凭表面现象、历史经验或"先试一下"的猜测式随机修补。Bug 修复前先给出"为什么会这样"的证据链（复现步骤/日志/调用栈），修复后用最小复现验证根因确实消除——"无测试不闭环"。规格/需求分析同理：拆解本质诉求，而非照搬表面描述；`/opsx-explore` 阶段就用第一性原理对齐问题本源。
- **对抗式评审（先假设自己错了）**：评审（自审、代码/规格/验收评审）默认立场是"当前方案可能是错的"，主动寻找漏洞而非确认结论。从反面攻击自己的方案：边界条件、空值、并发竞态、热路径性能（O(1) 红线）、数据一致性、错误路径、WSL/Windows 路径差异等。可借助 `/grill-me`、`/grilling` 或 openspec verify 阶段做对抗性质疑；被质疑时不得以"惯例如此"搪塞，须用代码/测试/数据证据回应。重大架构/性能决策落地前先做一次对抗式评审（可咨询 oracle），再进入实现。
- 如果自行测试、验证、分析有问题，告诉用户手动测试，并给出测试方法。如果自测卡住需要解决很多疑难问题，如实告诉用户，由用户帮忙解决。
