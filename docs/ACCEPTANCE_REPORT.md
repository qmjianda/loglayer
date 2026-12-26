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
| 前端单测 | `npm test` | 118 files / 735 tests passed |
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

## UI 手动测试清单（人工验收时执行）

自动化（Vitest 721 + light E2E 64 + heavy E2E 5）已覆盖下列路径；发布前在目标桌面环境用内嵌前端二进制再做一次人工冒烟：

1. 启动 `target/release/loglayer --no-browser`，浏览器打开提示地址，确认明/暗主题切换、顶部工具栏与侧栏布局无回退。
2. 打开小日志并分屏，切换标签/方向；验证行选择与复制、Ctrl/Cmd+F 查找、F3/Shift+F3、命令面板（Ctrl/Cmd+Shift+P）。
3. 打开 1.3GB 日志，切换时间范围/级别/JSON/高亮/替换图层，滚动、查找并确认无明显卡顿或错位。
4. 添加书签与注释、跟随追加/截断/轮转，确认书签锚点（含悬空提示）与导出内容正确。
5. 刷新页面验证工作区/标签/搜索/书签恢复；用损坏的 `workspace.json` 或 localStorage 验证回退且不白屏。
6. 检查无登录、分享、团队或知识库入口；仅本机回环监听。

## 未完成 / 后续

1. **任务 6.5**：上述人工清单确认后，将 `openspec/rewrite-local-engine-preserve-ui` 合并切换至主线并归档变更（当前主工作区有未提交改动，未触碰；当前分支未合并）。
