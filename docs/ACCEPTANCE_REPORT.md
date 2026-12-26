# 验收报告（rewrite-local-engine-preserve-ui）

日期：2026-12-26；分支：`openspec/rewrite-local-engine-preserve-ui`。

## 已完成门禁

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| Rust 单测 + 协议 + 语义对拍 | `cargo test --workspace` | 核心 53 + 对拍 6 + local 42 + protocol 10 = 111 全通过 |
| 语义对拍 harness | `cargo test -p loglayer-core --test parity_harness` | 6 passed（搜索/过滤/时间/JSON/编码/渲染，0 diff） |
| 性能小 fixture 门禁 | `cargo run --release --quiet -p loglayer-core --example perf_gate` | pass=true（见 `docs/bench-baseline.json`） |
| 1.3GB 参考基准 | `native_bench` 记录见 `docs/BENCHMARKS.md` | 索引 184–211ms、RssAnon 5.1–5.9MiB、窗口 p99 0.15–0.17ms、搜索 53–55ms、首次时间过滤 455–460ms、二次 46–47ms |
| 前端类型/静态检查 | `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check` | 通过 |
| 前端构建 | `npm run build` | 通过 |
| 前端单测 | `npm test` | 119 files / 735 tests passed |
| light Playwright E2E | `python3 -m pytest tests/e2e -m "e2e and not heavy" -q` | 64 passed, 6 deselected |
| heavy 1.3GB Playwright E2E | `python3 -m pytest tests/e2e -m "e2e and heavy" -q` | 6 passed, 64 deselected |
| 单二进制（内嵌前端）冒烟 | `cargo build --release -p loglayer-local --features embed-frontend && node scripts/smoke.mjs target/release/loglayer` | OK（内嵌资源 + `/rpc` 打开/时间过滤/搜索/书签/导出） |
| 变更校验/版本同步 | `openspec-cn validate rewrite-local-engine-preserve-ui --strict`、`python3 tools/release.py --check` | 通过 / 版本一致 0.4.0 |

说明：heavy E2E 首轮暴露“大文件打开时首次 syncAll 早于宿主提交 → not_found 控制台错误”，已在 `bridge_client.ts` 静默跳过并补单测（`bridge_client.test.ts`），重跑 5/5 通过。

## 团队扩展缝与本地边界

- 不透明 `SourceId`/`SourceVersion`（含 cutoff）、`ContentAnchor`、`EvidenceExcerpt`、`Principal` 仅保留在 `loglayer-protocol` 与领域文档中；序列化测试验证不含宿主绝对路径（`domain_tests::content_anchor_and_evidence_serialize_without_filesystem_paths`、`source_version_cutoff_roundtrips`）。
- 本地模式使用 `Principal::local()`，无数据库/CRDT/MCP/登录/分享入口；核心仅依赖字节源，宿主路径与状态持久化位于 `loglayer-local`。

## 任务 6.2 清理结果

- `crates/loglayer-local/src/main.rs` 已移除全部旧 `/api/*` 与 `/ws` 兼容路由、旧中间件及 `plan_service.rs`，仅保留类型化 `/rpc` 与公开 `GET /health`。
- `AppState` 移除 legacy 广播通道/`emit`，`access.rs` 移除 REST 只读路径表；只读/token/允许根目录校验保留在 RPC 层。
- `bridge_client.ts`/前端无 localStorage 业务副本、无 REST/WS 客户端调用；`utils/auth.ts` 仅保留 RPC WebSocket token 注入。
- E2E 清理与直连用例迁移到 `/rpc`（`tests/e2e/rpc_reset.mjs` + `helpers.rpc`）；`scripts/smoke.mjs`、`check_e2e_platform.py`、Docker healthcheck、CI 均改为 `/health`。
- 6.2 清理后最终复跑：light E2E 64 passed（220.36s）、heavy 1.3GB E2E 5 passed（80.40s），release/debug 冒烟与 perf_gate 均通过；文档同步更新。

## 滚动几何与滚动条人体工程学修复（手动测试发现）

- 根因：内容窗口 `translateY` 在滚动容器内贡献可滚动溢出，滚动到底时 `scrollHeight` 被撑大，拖动可继续过滚；滚轮被 `maxPhysicalScroll` 钳制无法到达同一位置；1px 物理舍入在 15× 缩放比下放大为约 15px 逻辑偏差；Overview Ruler 以 `absolute right-0 width:12 z-index:5` 覆盖 10px 原生纵向滚动条，`::-webkit-scrollbar-corner` 未样式化导致白块。
- 修复：
  - `viewerGeometry` 增加显式底部留白（半屏逻辑高度）并纳入统一物理/逻辑滚动范围；内容窗口父层用 `top: scrollTop`（避免大数 transform 精度损失）+ `overflow: clip` 裁剪到视口，内层仅承担逻辑窗口偏移，`scrollHeight` 不再被内容层撑大；滚轮与拖动共用同一上限。
  - 新增 `VirtualScrollbar` 自绘纵向滚动条（最小滑块 44px、拖动/轨道点击、ARIA），Chromium 隐藏原生纵向滚动条保留原生横向；非 WebKit 回退原生滚动条；`Ruler` 移入独立列不再覆盖滚动条；补齐 `::-webkit-scrollbar-corner` 主题色。
  - Overview Ruler 仅在存在图层分布/书签标记时渲染，并移除自带滚动位置指示框，避免与自绘滚动条并列成“两个进度条”。
  - 新增/更新测试：`viewerGeometry.test.ts`、`viewportTranslate.test.ts`、`scrollbar.test.ts`、`VirtualScrollbar.test.tsx`、`LogViewer.scrollbars.test.tsx`、`tests/e2e/test_large_scroll_ergonomics.py`（heavy）。
- 验证：全量 Vitest 118 files / 735 passed；light E2E 64 passed（6 deselected）；heavy E2E 6 passed（含 22.9M 行滚轮/拖动到底、最后一行完整可见、底部半屏留白、滑块 ≥44px、Ruler/滚动条不重叠、横向滚动行号 sticky）；`tsc`/ESLint/Prettier/`npm run build`/release 冒烟均通过。

## 任务 6.5 最终验收重跑

- Rust：`cargo test --workspace` 共 111 通过（核心 53 + 对拍 6 + local 42 + protocol 10）；`perf_gate` pass=true（小 fixture：index 0.99ms、window p99 0.199ms、search 1.42ms、firstTime 4.41ms、secondTime 2.21ms、RssAnon 0.5MiB，均低于预算）。
- 前端：`npm test` 119 files / 735 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过；release 内嵌前端二进制冒烟通过。
- E2E：light 64 passed（6 deselected）；heavy 1.3GB 6 passed（64 deselected），含 22.9M 行滚轮/拖动到底、最后一行完整可见、底部半屏留白、滑块 ≥44px、横向滚动行号 sticky。
- 修复验收中暴露的用例间竞态：`test_inspector_bookmarks` 删除书签只等待 UI 乐观更新，用例结束清理工作区时与在途 `toggle_bookmark` RPC 竞态，书签可能残留并导致后续 `test_inspector_bookmark_cache` 计数为 2；新增 `_wait_bookmark_total` 等待后端书签数落定，连续 8 次整文件复跑与 light 全量 E2E 通过。
- 变更校验：`openspec-cn validate rewrite-local-engine-preserve-ui --strict`、`python3 tools/release.py --check` 通过；`fix-logviewer-scroll-geometry` 已归档（`openspec/changes/archive/2026-12-26-fix-logviewer-scroll-geometry/`），主规范新增 `openspec/specs/log-viewer-scroll-ergonomics/spec.md`。
- 手动验证：用户已确认最新 release 的滚动/滚动条/单一进度条效果无问题。

## UI 手动测试清单（人工验收时执行）

自动化（Vitest 721 + light E2E 64 + heavy E2E 5）已覆盖下列路径；发布前在目标桌面环境用内嵌前端二进制再做一次人工冒烟：

1. 启动 `target/release/loglayer --no-browser`，浏览器打开提示地址，确认明/暗主题切换、顶部工具栏与侧栏布局无回退。
2. 打开小日志并分屏，切换标签/方向；验证行选择与复制、Ctrl/Cmd+F 查找、F3/Shift+F3、命令面板（Ctrl/Cmd+Shift+P）。
3. 打开 1.3GB 日志，切换时间范围/级别/JSON/高亮/替换图层，滚动、查找并确认无明显卡顿或错位。
4. 添加书签与注释、跟随追加/截断/轮转，确认书签锚点（含悬空提示）与导出内容正确。
5. 刷新页面验证工作区/标签/搜索/书签恢复；用损坏的 `workspace.json` 或 localStorage 验证回退且不白屏。
6. 检查无登录、分享、团队或知识库入口；仅本机回环监听。

## 未完成 / 后续

1. **任务 6.5 合并切换**：全部门禁已绿、人工验证通过；合并前需处理主线差异：
   - `main` 已前进到 0.5.0，含当前分支未包含的提交（`bbc5601` 非法日志文件确认与转换、`7c9f8fa` 只读工作区大文件打开与概览标尺交互、`985fc06` AI 开发者评估基准文档等），直接合并会覆盖/丢失这些功能与文档。
   - 主工作区 `/mnt/d/Project/loglayer` 有未提交 `AGENTS.md`（版本发布标准）改动及未跟踪 `openspec/changes/add-team-log-investigation-workflow/`，未触碰；需确认保留方式。
   - 上述决策后再合并 `main`、补齐/移植需保留的 0.5.0 能力，切回主线并归档 `rewrite-local-engine-preserve-ui`。
