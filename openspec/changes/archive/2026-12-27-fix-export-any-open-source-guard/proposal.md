# Proposal

## Why

`export_logs` 在写入前只校验输出路径不等于**当前导出会话**的源文件；当另一个日志文件 B 已在其他标签页/会话打开时，从 A 导出到 B 的路径会 `File::create` 截断 B：

- B 会话仍持有 B 的只读 mmap，后续读取/渲染 B 触发 `SIGBUS` 导致宿主进程崩溃（P0）；B 源日志内容被覆盖丢失。
- `./` 别名、符号链接/硬链接同样绕过。
- 既有回归测试只覆盖单会话同源覆盖，遗漏“任一已打开会话源文件”这一同类入口。

先红证据：`host::tests::export_logs_rejects_overwriting_any_opened_source_file` 在旧代码上 `export_logs` 返回 `Ok(ExportLogs { success: true, path: .../b.log })` 并把 `b.log` 覆盖为 A 的导出内容。

## What Changes

- `AppState` 新增共享防线 `any_open_source_matches(target)`：在 sessions 锁外逐个比对所有已打开会话的 `source_path` 与 `source.path`（gzip 解压派生源）与目标路径的文件身份（复用 `access::paths_refer_to_same_file`，覆盖 `./`、符号链接、Unix 硬链接、Windows 大小写）。
- `export_logs` 在 `File::create` 之前同时检查全部已打开会话与当前导出快照的源路径，命中返回 `InvalidInput` 且不触碰任何文件；保留快照路径检查以覆盖导出期间会话被关闭的竞态。
- 新增宿主回归测试覆盖其他打开会话、`./` 别名、符号链接以及拒绝后其他会话仍可正常读取。

## Capabilities

### Modified Capabilities

- `export-visible-view`：导出来源保护范围从当前会话扩展到任意已打开会话的源文件。

## Impact

- 宿主：`crates/loglayer-local/src/state.rs`（共享判定）、`crates/loglayer-local/src/host.rs`（导出预检）
- 无协议/前端/核心/版本变化。
