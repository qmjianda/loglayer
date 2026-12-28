# Design

- **根因**：手写参数循环把未匹配的 `--*` 一律忽略、值缺失/非法时静默跳过，且不支持 `=` 拆分；安全相关开关（只读/白名单/令牌）可被静默丢弃或吞掉后续开关。
- **共享防线**：`parse_cli_args` 纯函数返回 `Result<CliAction, String>`（`Run(CliArgs)` / `Version` / `Help`），是启动流程唯一解析入口；`main` 仅负责把 `Err` 打印 `[CLI] ...` + 用法并以退出码 2 退出。所有取值选项经 `take_option_value` 统一处理内联值与下一 token（拒绝把 `--*` 选项或 `--` 当值），布尔开关经 `reject_inline_value` 拒绝内联值。
- **契约**：`--port=0`/`--host=...`/`--token=...`/`--allowed-root=...` 与空格写法等价；`--port` 解析为 `u16`（`0` 合法，负数/超范围/非数字报错）；未知 `--*`/`-x` 报错；`--` 之后全部为路径（允许 `--weird.log`）；`--token=` 保留 `Some("")` 以覆盖 `LOGLAYER_TOKEN`（延续轮66令牌解析语义）；重复选项后者生效；保留 `-p`/`-h`。
- **不改变**：`AccessPolicy::resolve`/`access.rs` 令牌与白名单语义、`url_with_token`、IPv6/临时端口输出、只读门禁分类、CLI 位置参数白名单校验与非法日志文件检查。
- **扫描结论**：运行时二进制中只有 `main.rs` 手写解析 CLI 参数；`crates/loglayer-core/examples/*`、`crates/loglayer-protocol/src/bin/export-ts.rs` 为开发/构建工具且只接收简单位置参数/`--check`/`--full`，非运行时安全入口，记录为非本族范围。
- **验证**：旧实现上 `crates/loglayer-local/tests/cli_argument_parsing.rs` 两条集成测试失败（`--read-only=true` 仍启动服务、`--port=not-a-number` 仍启动服务）；修复后 3 条集成测试 + 3 条 `main::tests` 单元测试全绿。
