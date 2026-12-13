# Proposal

## Why

WSL 下 `npm run e2e` 的预检只用 `ss` 判断端口占用，无法识别占用 12345 的是 Windows 上的 LogLayer backend。Windows 进程能通过 conftest 的 `/api/platform` 就绪探针，却看不到 WSL `/tmp` 下的测试日志，最终表现为大量“打开文件/找元素”超时。2026-12-13 基线首跑因此出现 53 个假失败、浪费 15 分钟；这类失败会被误判为代码回归。

## What Changes

- `scripts/e2e-env-check.sh` 在检测到 12345 被占用时，请求 `http://127.0.0.1:12345/api/platform`，与本机 `platform.system()` 比较。
- 若远端平台与本机不一致（如 WSL 本机 Linux、端口返回 Windows），标记为 crit 并以退出码 2 结束，提示先停止 Windows backend；不再继续跑 e2e。
- 同平台占用仍按现有非关键警告处理（退出码 1），不影响 `--reuse`。
- 新增 `scripts/check_e2e_platform.py` 承载探测与比较逻辑，便于单测；shell 只负责编排。
- 新增 `tests/unit/test_e2e_platform_check.py`，覆盖平台不一致、同平台、探测失败、env-check 集成阻断四类场景。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `e2e-env-check`: 端口占用判定从“仅警告”细化为“跨平台 backend 占用必须阻止运行”。

## Impact

- 脚本：`scripts/e2e-env-check.sh`、新增 `scripts/check_e2e_platform.py`
- 测试：新增 `tests/unit/test_e2e_platform_check.py`
- 文档：`AGENTS.md` 的 e2e 故障排查说明补一句跨平台 backend
- 不影响 backend/frontend 运行时与现有 58 个 e2e 用例
