# Design

## Context

参见 `proposal.md`。当前 CI 的前端矩阵是 Node 20/22，发布 job 也使用 Node 20；Node 20 已于 2026-04 EOL，Vitest 5 等后续工具链的最低要求已是 Node 22.12。GitHub Actions 的 checkout/setup/artifact/Docker 系列仍指向 Node 20 运行时，最近一次 Release 已出现弃用告警。

`scripts/e2e.sh` 已按“无交互、退出码透传、可被 CI 复用”设计，但 `.github/workflows/` 中没有任何 e2e job，58 个 light 用例只在本地执行。文档方面，英文 README 仍描述“监视不会自动重建索引”，与 `incremental-file-watch-tail` 及 `_refresh_watched_file` 的实现相反；Node 要求、轮询间隔和 AGENTS 的内存限制描述也与代码不一致。

工作区恢复失败路径已能结束 loading 并降级为历史文件，但只写 `console.error`，没有用户可见提示；恢复测试已覆盖“降级”但未覆盖“提示”。

## Goals / Non-Goals

**Goals:**

- 让 CI 与发布基线统一到 Node 22/24，消除 Node 20 EOL 与 Actions 弃用告警。
- 用 PR + 每日定时 + 手动触发三种入口把 light e2e 纳入 CI。
- 让 README/AGENTS 的运行时、监视、内存描述与实现一致，并用单元测试锁定关键文案。
- 工作区恢复失败时给用户明确的错误 toast，同时保持历史条目与其余文件恢复。

**Non-Goals:**

- 不升级 Vitest 5、jsdom 31 或其他非必要依赖。
- 不引入 macOS/arm64 构建。
- 不修改后端 API、索引、搜索或图层行为。
- 不把 heavy e2e 放进 CI（仍保留手动/本地）。
- 不调整分支保护或把 e2e 设为 required check（留给维护者决定）。

## Decisions

### 1. Node 22/24 矩阵，发布固定 Node 22

- 前端 CI：`node-version: ['22', '24']`；`package` 与 `release` 使用 Node 22。
- `package.json` engines 从 `^20.19.0 || >=22.12.0` 收紧为 `>=22.12.0`。
- `.nvmrc` 保持 22，与本地默认一致。
- 不选 Node 20/24：Node 20 已 EOL；22 是当前维护 LTS，24 是下一 LTS，覆盖“最低支持 + 最新 LTS”两端。
- 不选仅 Node 24：会让仍在使用 Node 22 LTS 的贡献者无法本地验证。

### 2. Actions 一次性升级到 Node 24 运行时

升级清单（均为当前最新稳定主版本）：

- `actions/checkout@v7`
- `actions/setup-node@v7`
- `actions/setup-python@v7`
- `actions/upload-artifact@v7`
- `actions/download-artifact@v8`
- `docker/setup-buildx-action@v4`
- `docker/login-action@v4`
- `docker/metadata-action@v6`
- `docker/build-push-action@v7`
- `softprops/action-gh-release@v3`

考虑过的替代方案：

- 只升到“刚好支持 Node 24”的最低主版本：仍需多次跨大版本升级，收益低。
- 保留旧版本并忽略告警：Node 20 运行时最终会被 GitHub 移除，属于定时炸弹。

`download-artifact@v8` 默认在摘要不匹配时失败（而非警告），这是更安全的默认值；当前 artifact 均由同一 workflow 内上传，摘要应一致。`upload-artifact@v7` 的 ESM 迁移与 direct upload 新参数不影响现有 `name/path` 用法。

### 3. 独立 `e2e.yml`，PR + 每日定时 + 手动触发

- 新增 `.github/workflows/e2e.yml`，不塞进 `ci.yml`：
  - 保持主 CI（后端/前端/打包）反馈时间稳定；
  - e2e 需要 Playwright + chromium + 前后端进程，资源与失败模式独立；
  - 定时任务只跑 e2e，不重复整条 CI。
- 触发：`pull_request`、`workflow_dispatch`、`schedule`（每日 UTC 18:00，约北京时间 02:00）。
- 运行环境：`ubuntu-latest`、Node 22、Python 3.12、`timeout-minutes: 30`。
- 步骤：
  1. checkout
  2. setup-node 22 + `npm ci`
  3. setup-python 3.12 + `pip install -e ".[dev]" -c constraints.txt`
  4. `python -m playwright install --with-deps chromium`
  5. `npm run e2e`（默认 light，`-m "e2e and not heavy"`）
- 并发组按 workflow + ref 取消旧运行，避免同一 PR 多次推送堆积。
- light e2e 不依赖 gitignored 的 `tests/logs/*.log`；测试需要的中等日志在 `tmp_path` 生成，保证本地与 CI 输入一致。
- 失败时 pytest 输出已包含 backend/vite 日志；不额外引入 artifact 上传，避免为失败日志增加复杂度。

### 4. 文档修正用契约测试锁定

- 更新英文/中文 README：
  - Node 要求改为 22.12+；
  - 文件监视描述改为“追加增量索引、截断/替换重建”；
  - 轮询间隔改为 1.2s；
  - 删除“完整加载所有行”的错误描述。
- 更新 AGENTS 的内存限制描述。
- 新增/扩展单元测试断言关键文案：
  - 不出现 `does not automatically re-index`、`Node.js 18+`、`完整加载所有行`；
  - 出现 `22.12`、增量刷新语义、1.2s。
- 选择测试而不是只靠 review：文档漂移已经发生过一次，文本契约能在 CI 中提前失败。

### 5. 恢复失败 toast 复用现有 Toast 组件

- 在 `useWorkspaceConfig` 的 `markRestoreFailure` 中调用 `showToast`：
  - message: `无法打开文件`
  - description: 文件名 + `路径不存在或已变更`
  - type: `error`
- 保留现有 `wasOpen=false` 降级逻辑；toast 不阻塞恢复流程。
- 每个失败文件对应一次 promise 失败回调，天然只提示一次；不需要额外 Set。
- 测试中 mock `showToast`，断言失败时调用、成功时不调用。

### 6. 目录请求只应用最新结果

- E2E 在 CI 暴露：打开 RemotePathPicker 时会先加载根目录，测试随后输入目标目录；若根目录请求晚返回，会把列表覆盖回根目录，目标文件消失。
- 在 `RemotePathPicker` 增加请求序号 ref：每次 `loadDirectory` 递增序号，异步返回后只有最新序号可以写 `items/currentPath/error/loading`。
- 不选“让 e2e helper 等根目录加载完再输入”：真实用户同样可能快速切换目录，修组件才能消除根因。
- 新增 `RemotePathPicker.test.tsx`，用两个可控 Promise 复现“旧请求晚返回”，先红后绿。

### 7. dev-only 依赖告警用 `npm audit fix`

- 仅更新 lockfile 中的 cross-spawn、browserslist、undici 等传递依赖。
- 不升级直接依赖主版本；修复后跑 `npm audit`、`npm test`、`npm run build`。

## Risks / Trade-offs

- **Node 24 在 CI 首次运行可能暴露兼容性问题** → 本地 Node 22 全量验证；CI 矩阵同时保留 22，若 24 失败可先定位是运行时还是代码问题。
- **Actions 大版本升级可能改变默认行为** → 所有用法都是标准输入（checkout、setup、artifact name/path、docker build），已核对各主版本 release notes；首次推送后观察完整 CI/Release。
- **e2e 在 CI 可能 flaky 或超时** → 仅 light 套件、30 分钟超时、并发取消、保留 pytest 服务日志；若出现环境问题，先修稳定性再设为 required。
- **每日定时任务消耗 runner 分钟** → 每日一次 light e2e 约 5–8 分钟，可接受；后续可按需改为每周。
- **文档契约测试可能因合理改版误报** → 只锁定容易再次漂移的关键短语，不逐字比对全文。
- **目录请求竞态修复改变加载顺序语义** → 只允许最新请求写回；用户主动进入新目录后，旧目录的成功或失败响应都被忽略，符合“最后一次操作生效”的预期。

## Migration Plan

1. 先更新配置契约与文档测试（红）。
2. 更新 workflow、package.json、README/AGENTS、toast 实现（绿）。
3. 本地跑 pytest、vitest、tsc、lint、format、build；e2e light 作为发布前手动验证。
4. 推送分支/PR 后观察 CI 与 E2E workflow；确认 Node 24 与 Actions 新版本全绿后再合并。
5. 回滚策略：workflow 与 engines 变更集中在少数文件，可直接 revert 本次提交；不涉及数据迁移。

## Open Questions

- 是否把 E2E job 设为分支保护的 required check、以及定时任务频率是否改为每周，留给维护者按 runner 额度决定。
