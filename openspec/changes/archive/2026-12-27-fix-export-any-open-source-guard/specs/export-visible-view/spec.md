## MODIFIED Requirements

### Requirement: 导出不得覆盖当前打开的源文件

`export_logs` 的写目标路径解析后 MUST NOT 指向任意已打开会话的源文件（含当前导出会话、其他打开文件会话以及它们的 gzip 解压派生源；包含相对路径别名、符号链接与 Unix 硬链接）；命中 MUST 在创建/截断输出文件前返回 `InvalidInput` 且不得截断或改动任何源文件。

#### Scenario: 输出路径等于打开的源文件

- **WHEN** 打开 `app.log` 后调用 `export_logs` 且 `output_path` 指向同一个 `app.log`（或 `./app.log`、指向它的符号链接/硬链接）
- **THEN** 返回 `InvalidInput` 错误
- **AND** 源日志内容保持不变且宿主不崩溃

#### Scenario: 输出路径等于其他已打开会话的源文件

- **WHEN** 同一宿主机同时打开 `a.log`（会话 A）与 `b.log`（会话 B），调用 `export_logs` 从 A 导出且 `output_path` 指向 `b.log`（或其 `./b.log`、符号链接）
- **THEN** 返回 `InvalidInput` 错误
- **AND** `b.log` 内容保持不变
- **AND** 会话 B 仍可正常读取窗口，不触发 SIGBUS 或陈旧内容
