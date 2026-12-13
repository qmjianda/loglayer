# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_e2e_platform_check.py`：本地 HTTP server 返回跨平台字符串时，`scripts/check_e2e_platform.py` 退出码 3 且输出原因。
- [x] 1.2 同文件：返回同平台字符串时退出码 0。
- [x] 1.3 同文件：端口无服务/非 JSON 时退出码 0（探测失败不阻断）。
- [x] 1.4 同文件：伪 `ss` 报告 12345 被占用、伪 `python3` 让 helper 返回 3 时，`scripts/e2e-env-check.sh` 退出码 2 且输出跨平台提示。
- [x] 1.5 运行 `python3 -m pytest tests/unit/test_e2e_platform_check.py -q` 确认失败（红）。

## 2. 实现

- [x] 2.1 新增 `scripts/check_e2e_platform.py`：请求 `/api/platform`、比较本机平台、退出码 0/3。
- [x] 2.2 `scripts/e2e-env-check.sh` 在 12345 被占用时调用 helper；退出码 3 转 `crit`，其余保持警告。
- [x] 2.3 运行验收测试转绿。

## 3. 验证

- [x] 3.1 `npm run e2e:env` 正常环境输出就绪或警告，退出码 0/1。
- [x] 3.2 模拟 Windows backend（本地 HTTP 返回 `"Windows"`）时 `npm run e2e:env` 退出码 2 且提示停止 Windows backend。
- [x] 3.3 `python3 -m pytest -q` 全绿（288 passed）。
- [x] 3.4 `ruff check backend tests scripts/check_e2e_platform.py` 通过。
- [x] 3.5 `npm run e2e` 保持 58 passed / 5 deselected（226.15s）。

## 4. 文档与收尾

- [x] 4.1 `AGENTS.md` 的 e2e 说明补充“跨平台 backend 占用会被预检阻止”。
- [x] 4.2 勾选任务并运行 `openspec-cn validate harden-e2e-platform-preflight --strict`。
