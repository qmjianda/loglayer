# Design

## Context

e2e 的服务生命周期由 `tests/e2e/conftest.py` 管理：默认杀掉占用 12345/3000 的进程并启动 WSL backend + Vite。WSL 内 `ss` 看不到 Windows 进程，`kill_existing_servers()` 也杀不掉它；但 Windows backend 与 WSL 共享 `127.0.0.1:12345`，conftest 的 HTTP 就绪探针会成功，于是测试连上了看不到 WSL `/tmp` 的 backend。

`/api/platform` 返回 `platform.system()` 字符串（`"Windows"` / `"Linux"` / `"Darwin"`），是判断 backend 所在系统最直接的契约。

## Decisions

1. **在环境自检阶段拦截，而不是 conftest 启动后拦截**
   - `scripts/e2e-env-check.sh` 是 `npm run e2e` 与 `npm run e2e:env` 的共同入口，先于 pytest 执行；在这里失败能给出清晰提示，避免 15 分钟无效运行。
   - conftest 仍保留现有就绪探针；本次不改服务生命周期，缩小变更面。

2. **用独立 Python 小工具承载探测与比较**
   - `scripts/check_e2e_platform.py`：请求 `/api/platform`，与本机 `platform.system()` 比较。
   - 退出码：`0` = 同平台或探测失败；`3` = 跨平台（与 argparse 的 `2` 区分）。
   - 失败时打印一行可读原因，shell 负责转成 `crit` 文案。
   - 理由：shell 内联 `curl + python -c` 难测；独立工具可用本地 HTTP server 做真实协议测试。

3. **只检查 12345，不检查 3000**
   - 3000 是 Vite，始终由本机启动；跨平台 backend 只可能占用 12345。

4. **探测失败不阻断**
   - 端口可能被其他服务占用，或 backend 版本较旧没有 `/api/platform`；无法确认跨平台时保持现有“警告、继续”行为，避免误伤。

5. **同平台占用仍按警告处理**
   - 保持 `--reuse` 模式可用；默认模式仍由 conftest 杀进程重启。

## Test Strategy

- `tests/unit/test_e2e_platform_check.py`：
  1. 本地 `ThreadingHTTPServer` 返回与 `platform.system()` 不同的字符串 → 退出码 3 + 提示。
  2. 返回同平台字符串 → 退出码 0。
  3. 端口无服务 → 退出码 0（探测失败）。
  4. 用伪 `ss` 报告 12345 被占用、伪 `python3` 让 helper 返回 3，运行 `scripts/e2e-env-check.sh` → 退出码 2 且输出跨平台提示。
- 手动验证：`npm run e2e:env` 正常环境仍为就绪/警告；`npm run e2e` 保持 58 passed。

## Risks / Trade-offs

- **平台字符串不一致**：`/api/platform` 与 `platform.system()` 都来自 Python 标准库，契约一致；不做大小写/别名归一化，避免掩盖真实差异。
- **2s 超时**：本地 HTTP 请求足够；超时按探测失败处理，不阻断。
- **新增脚本**：约 40 行，换取可测试性；不引入第三方依赖（`urllib.request`）。
- **不影响 Windows 本机 e2e**：Windows 本机运行时本机平台与 backend 平台一致，仍走警告/复用逻辑。

## Alternatives Considered

- **只增强 `ss` 输出解析**：WSL 看不到 Windows PID，无法判断。
- **在 conftest 中比较 `/api/platform`**：失败发生在 pytest 启动后，且需要改服务生命周期；不如预检直接。
- **直接杀掉 12345 上的 Windows 进程**：WSL 无法可靠操作 Windows 进程，且有误杀风险。
