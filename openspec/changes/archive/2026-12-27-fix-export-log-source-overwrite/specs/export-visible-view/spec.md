# Spec Delta

## ADDED Requirements

### Requirement: 导出行数上限在两个导出入口保持一致

`export_visible_content`（浏览器下载）与 `export_logs`（宿主写入文件）MUST 共用同一规范上限 100,000 行：可见行超过上限时两个入口都只导出前 100,000 行，不得因入口不同产生行数漂移。

#### Scenario: 宿主文件导出超限截断

- **WHEN** 当前打开文件有 100,001 行可见行，调用 `export_logs` 导出到白名单内输出文件
- **THEN** 输出文件仅包含前 100,000 行
- **AND** 与 `export_visible_content` 使用同一上限常量

### Requirement: 导出不得覆盖当前打开的源文件

`export_logs` 的写目标路径解析后 MUST NOT 指向当前会话的源文件（包括相对路径别名、符号链接与硬链接）；命中 MUST 在校验阶段返回 `InvalidInput` 且不得截断或改动源文件。

#### Scenario: 输出路径等于打开的源文件

- **WHEN** 打开 `app.log` 后调用 `export_logs` 且 `output_path` 指向同一个 `app.log`（或 `./app.log`、指向它的符号链接/硬链接）
- **THEN** 返回 `InvalidInput` 错误
- **AND** 源日志内容保持不变且宿主不崩溃
