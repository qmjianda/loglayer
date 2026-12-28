# local-access-security Delta

## ADDED Requirements

### Requirement: CLI 选项解析兼容等号语法并严格拒绝非法参数

本地宿主 CLI MUST 同时支持 `--option value` 与 `--option=value` 两种写法（`--port`、`--host`、`--token`、可重复 `--allowed-root`），两种写法必须产生相同配置并令令牌、只读模式与允许根目录白名单生效。布尔开关（`--no-browser`、`--read-only`）与 `--version`/`--help` MUST 拒绝内联值。未知选项、缺值（包括值选项后紧跟另一 `--*` 选项或 `--`）、非法 `--port`（非数字或超出 `u16` 范围）MUST 向 stderr 输出带 `[CLI]` 前缀的错误与用法并以退出码 2 立即退出，不得启动服务、不得静默忽略安全相关配置。`--` MUST 终止选项解析，其后所有参数（包括以 `--` 开头的名称）均按位置路径处理。`--token=` 显式空值 MUST 保留为显式 CLI 令牌（覆盖 `LOGLAYER_TOKEN` 后裁剪为空视为未配置）。

#### Scenario: 等号形式的安全选项生效

- **WHEN** 以 `--no-browser --port 0 --allowed-root=<根目录> --token=secret-token <根目录外路径>` 启动
- **THEN** 启动日志包含令牌访问 URL 与需要令牌提示
- **AND** 白名单外 CLI 路径输出 `[CLI] Path outside allowed roots: ...` 并被跳过

#### Scenario: 非法或未知选项快速失败

- **WHEN** 传入 `--port=not-a-number`、`--port 70000`、`--token`（缺值）、`--token --read-only`、`--allowed-root`（缺值）、`--read-only=true` 或未知 `--unknown-flag`
- **THEN** 进程不启动服务，stderr 输出 `[CLI]` 错误与用法，退出码为 2

#### Scenario: 选项终止符后按路径处理

- **WHEN** 以 `--` 传入以 `--` 开头的日志文件名
- **THEN** 该名称被当作位置路径而非未知选项
