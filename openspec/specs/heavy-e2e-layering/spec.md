# heavy-e2e-layering Specification

## Purpose
1.3GB heavy e2e 通过独立定时/手动 workflow 与 heavy 模式环境自检（大日志与 ≥6GB 可用内存要求）隔离，常规 PR 仅运行 light e2e 与 128MB scale guard。

## Requirements

### Requirement: heavy e2e 独立入口

仓库 SHALL 提供 `.github/workflows/heavy-e2e.yml`，仅在 schedule 与 workflow_dispatch 触发（不在 pull_request 触发）；执行内存预检、生成 1.3GB 大日志并运行 `npm run e2e -- --heavy`。

#### Scenario: 定时或手动 heavy 运行

- **WHEN** 触发 heavy 工作流
- **THEN** 先检查运行器内存满足 heavy 要求，再生成 `tests/logs/large_test.log` 并执行 heavy e2e

#### Scenario: 常规 PR 不跑 heavy

- **WHEN** 普通 pull_request 触发 CI/E2E
- **THEN** 仅运行 light e2e 与 128MB scale guard，不生成/打开 1.3GB 日志

### Requirement: heavy 模式环境校验

`npm run e2e -- --heavy` 的环境自检 SHALL 在 heavy 模式下将缺失大日志或可用内存 <6GB 视为关键缺失（退出码 2）并给出生成/内存提示；light 模式保持原有行为。

#### Scenario: heavy 缺大日志

- **WHEN** `LOGLAYER_E2E_HEAVY=1` 且 `tests/logs/large_test.log` 不存在
- **THEN** 环境自检输出 crit 并以退出码 2 结束

#### Scenario: heavy 内存不足

- **WHEN** `LOGLAYER_E2E_HEAVY=1` 且 `/proc/meminfo` 可用内存 <6GB
- **THEN** 环境自检输出 crit 并以退出码 2 结束
