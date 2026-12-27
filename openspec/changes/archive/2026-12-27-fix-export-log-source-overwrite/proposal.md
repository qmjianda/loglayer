# Proposal

## Why

`export_logs` 允许把当前打开日志的可见视图导出到任意白名单内路径，但未校验输出路径是否指向当前打开的源文件本身：

- 输出路径等于源日志路径（或 `./` 等价路径、符号链接、硬链接别名）时，`File::create` 先截断源文件，随后只读 mmap 的导出流读取触发 `SIGBUS` 导致宿主进程崩溃，源日志内容也被破坏（P0 数据丢失/崩溃）。
- `export_logs` 未应用 `export-visible-view` 规范的行数上限（旧 Python `collect_visible_line_data` 默认 100000 行），`export_visible_content` 却限制前 100000 行，两个导出入口语义漂移。

先红证据：
- `export_logs_rejects_overwriting_opened_source_file` 在旧代码上触发 `signal: 7, SIGBUS`（测试进程直接崩溃）。
- `export_logs_applies_spec_line_limit` 在旧代码上导出 100001 行（期望 100000 行）。

## What Changes

- 在 `access.rs` 新增共享文件身份判定 `paths_refer_to_same_file`（canonicalize 解析相对段/符号链接，Unix 额外比较 `(dev, ino)` 覆盖硬链接）。
- `export_logs` 在 `File::create` 之前校验输出路径不得指向当前会话源文件（原路径或解压后派生源），命中返回 `InvalidInput` 且不改动源文件。
- 在 `loglayer-core::export` 抽共享常量 `MAX_EXPORT_LINES = 100_000`，`export_visible_content` 与 `export_logs` 均使用该上限，避免两处阈值漂移。
- 新增宿主与访问控制回归测试覆盖同名、`./` 别名、符号链接、硬链接及 100001 行截断。

## Capabilities

### Modified Capabilities

- `export-visible-view`：导出源文件保护与导出行数上限统一适用于浏览器导出与宿主文件导出。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`、`crates/loglayer-local/src/access.rs`
- 核心：`crates/loglayer-core/src/export.rs`（仅新增共享上限常量）
- 无协议/前端变化、不改版本号。
