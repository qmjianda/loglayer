# Tasks

## 1. 复现（红）

- [x] 1.1 `crates/loglayer-local/tests/cli_argument_parsing.rs::equals_syntax_enforces_token_read_only_and_allowed_roots`：旧实现忽略 `--allowed-root=`/`--token=` 且 `--read-only=true` 静默启动服务（先红）。
- [x] 1.2 `invalid_and_unknown_options_exit_with_code_two`：旧实现忽略未知/缺值/非法端口并绑定 12345 启动服务（先红）。
- [x] 1.3 `double_dash_allows_paths_starting_with_dashes`：`--` 之后路径按位置参数接受。

## 2. 实现

- [x] 2.1 `main.rs` 抽出 `CliArgs`/`CliAction`/`parse_cli_args`/`take_option_value`/`reject_inline_value`。
- [x] 2.2 支持 `--opt=value` 与 `--opt value`、重复 `--allowed-root`、`-p`/`-h`、`--`；未知/缺值/非法端口输出 `[CLI]` 错误与用法并以退出码 2 退出。
- [x] 2.3 新增单元测试 `cli_parses_equals_and_space_syntax_consistently`、`cli_rejects_unknown_missing_and_invalid_options`、`cli_double_dash_treats_rest_as_paths`。

## 3. 验证

- [x] 3.1 目标测试先红后绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-cli-arg-parsing --strict` 通过并归档主规范；README CLI 说明同步。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
