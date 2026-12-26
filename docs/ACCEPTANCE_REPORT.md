# 验收报告（rewrite-local-engine-preserve-ui）

日期：2026-12-26；分支：`openspec/rewrite-local-engine-preserve-ui`。

## 已完成门禁

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| Rust 单测 + 协议 + 语义对拍 | `cargo test --workspace` | 核心 53 + 对拍 6 + local 48 + protocol 10 全通过 |
| 语义对拍 harness | `cargo test -p loglayer-core --test parity_harness` | 6 passed（搜索/过滤/时间/JSON/编码/渲染，0 diff） |
| 性能小 fixture 门禁 | `cargo run --release --quiet -p loglayer-core --example perf_gate` | pass=true（见 `docs/bench-baseline.json`） |
| 1.3GB 参考基准 | `native_bench` 记录见 `docs/BENCHMARKS.md` | 索引 184–211ms、RssAnon 5.1–5.9MiB、窗口 p99 0.15–0.17ms、搜索 53–55ms、首次时间过滤 455–460ms、二次 46–47ms |
| 前端类型/静态检查 | `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check` | 通过 |
| 前端构建 | `npm run build` | 通过 |
| 前端单测 | `npm test` | 116 files / 721 tests passed |
| light Playwright E2E | `python3 -m pytest tests/e2e -m "e2e and not heavy" -q` | 64 passed, 5 deselected |
| heavy 1.3GB Playwright E2E | `python3 -m pytest tests/e2e -m "e2e and heavy" -q` | 5 passed, 64 deselected |
| 单二进制（内嵌前端）冒烟 | `cargo build --release -p loglayer-local --features embed-frontend && node scripts/smoke.mjs target/release/loglayer` | OK（内嵌资源 + `/rpc` 打开/时间过滤/搜索/书签/导出） |
| 变更校验/版本同步 | `openspec-cn validate rewrite-local-engine-preserve-ui --strict`、`python3 tools/release.py --check` | 通过 / 版本一致 0.4.0 |

说明：heavy E2E 首轮暴露“大文件打开时首次 syncAll 早于宿主提交 → not_found 控制台错误”，已在 `bridge_client.ts` 静默跳过并补单测（`bridge_client.test.ts`），重跑 5/5 通过。

## 任务 6.2 清理结果

- `crates/loglayer-local/src/main.rs` 已移除全部旧 `/api/*` 与 `/ws` 兼容路由、旧中间件及 `plan_service.rs`，仅保留类型化 `/rpc` 与公开 `GET /health`。
- `AppState` 移除 legacy 广播通道/`emit`，`access.rs` 移除 REST 只读路径表；只读/token/允许根目录校验保留在 RPC 层。
- `bridge_client.ts`/前端无 localStorage 业务副本、无 REST/WS 客户端调用；`utils/auth.ts` 仅保留 RPC WebSocket token 注入。
- E2E 清理与直连用例迁移到 `/rpc`（`tests/e2e/rpc_reset.mjs` + `helpers.rpc`）；`scripts/smoke.mjs`、`check_e2e_platform.py`、Docker healthcheck、CI 均改为 `/health`。
- light E2E 复跑 64 passed；文档同步更新。

## 未完成 / 后续

1. **任务 6.5**：最终合并/切换到主线与归档需在评审后执行；当前分支 `openspec/rewrite-local-engine-preserve-ui` 未合并。
