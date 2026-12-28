# Proposal

## Why

原生宿主 `main.rs` 使用手写 `while` 循环解析 CLI 参数，与旧 Python `argparse` 语义漂移且静默忽略错误：

- 标准等号写法 `--port=0`、`--host=0.0.0.0`、`--token=secret`、`--allowed-root=/data` 全部被当作未知 `--*` 参数丢弃：安全相关选项 `--token=...`/`--allowed-root=...` 不生效，用户以为已开启鉴权/白名单而实际未启用；`--host=0.0.0.0` 被忽略导致实际只绑定回环或绑定错误地址。
- 未知选项（如 `--readonly`、`--allow-root` 拼写错误）与 `--no-browser=x`/`--read-only=true` 被静默忽略，拼写错误的安全开关不会提示。
- 缺值/非法值被静默忽略或吞掉后续选项：`--token` 位于末尾或后跟 `--read-only` 时令牌为空/被吞（`--token --read-only` 会把 `--read-only` 当作令牌值并使只读模式失效），`--port abc`/`--port 70000` 静默回退默认端口 12345。
- 不支持 `--` 选项终止符，无法打开以 `--` 开头的路径。

旧实现使用 `argparse`，支持 `--opt=value`、对未知/缺值/非法参数打印错误并以退出码 2 终止、支持 `--` 分隔符。

## What Changes

- 在 `main.rs` 抽出纯函数 `parse_cli_args`（`CliArgs`/`CliAction`）统一解析并校验全部选项：
  - 支持 `--opt value` 与 `--opt=value`（`--port`/`--host`/`--token`/重复 `--allowed-root`），保留 `-p`/`-h` 别名与重复选项后者生效。
  - 布尔开关 `--no-browser`/`--read-only` 拒绝内联值；`--version`/`--help` 拒绝内联值。
  - 值选项缺值（含后一 token 仍是 `--*` 选项或 `--`）返回错误，避免吞掉安全开关。
  - `--port` 必须为 `u16` 数值（允许 `0`），非法值报错。
  - 未知 `--*`/`-x` 选项报错；`--` 之后全部按位置路径处理。
  - 解析错误输出 `[CLI] ...` 与用法并以退出码 2 终止，不启动服务。
- 新增单元测试与二进制集成测试（先红后绿）覆盖等号语法安全选项生效、错误参数退出码 2、`--` 路径分隔符。

## Capabilities

### Modified Capabilities

- `local-access-security`：新增「CLI 选项解析兼容等号语法并严格拒绝未知/缺值/非法参数」Requirement。

## Impact

- 仅 `crates/loglayer-local/src/main.rs`（CLI 解析）与 `crates/loglayer-local/tests/cli_argument_parsing.rs`；协议/前端/版本号/依赖无变化；正常 `--flag value` 用法与既有 `--port 0`/IPv6 行为保持不变。
