# Spec Delta

## ADDED Requirements

### Requirement: 访问令牌解析裁剪空白且 CLI 优先于环境变量

访问令牌解析 MUST 复现旧 Python `AccessPolicy.resolve` 语义：显式提供的 CLI 令牌（即使为空串或纯空白）MUST 优先于 `LOGLAYER_TOKEN` 环境变量，不得在 CLI 为空/纯空白时回退读取环境变量；选定的令牌值 MUST 裁剪前后空白，裁剪后为空 MUST 视为未配置（回环主机保持无鉴权，非回环主机触发自动生成随机令牌）；未提供 CLI 令牌时读取并同样裁剪 `LOGLAYER_TOKEN`，裁剪后为空视为未配置。鉴权比较 MUST 使用裁剪后的令牌值。

#### Scenario: CLI 与 env 令牌裁剪空白

- **WHEN** 以 `--token "  secret-token  "` 解析回环主机访问策略
- **THEN** 策略令牌为 `secret-token`，`Bearer secret-token` 通过鉴权，带空白值不匹配

#### Scenario: 显式空 CLI 令牌覆盖环境变量

- **WHEN** CLI 提供空串或纯空白令牌，同时 `LOGLAYER_TOKEN` 环境变量为非空令牌
- **THEN** 解析结果令牌为未配置（`None`），不得回退使用环境变量值

#### Scenario: 未提供 CLI 令牌时使用 env 并裁剪

- **WHEN** CLI 未提供令牌，`LOGLAYER_TOKEN` 为 `"  env-token  "`
- **THEN** 策略令牌为 `env-token`

#### Scenario: 空白结果按未配置处理

- **WHEN** 选定令牌裁剪后为空（例如 `LOGLAYER_TOKEN="   "`）
- **THEN** 解析结果视为未配置；非回环主机自动生成令牌，回环主机不启用鉴权
