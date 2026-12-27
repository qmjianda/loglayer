# export-visible-view Specification

## Purpose
让当前过滤后的分析结果可以离开应用，并补齐常见的带行号复制能力。

## Requirements

### Requirement: 导出当前可见视图

系统 SHALL 允许把当前文件过滤后的可见行导出为 TXT、JSON 或 CSV，并通过浏览器下载保存。

#### Scenario: 导出过滤结果

- **WHEN** 当前文件启用了图层或搜索过滤，用户执行导出命令
- **THEN** 导出内容只包含当前可见行
- **AND** 下载文件名包含源文件名和导出格式

#### Scenario: 导出格式

- **WHEN** 用户选择 TXT/JSON/CSV
- **THEN** 后端按对应格式生成内容
- **AND** TXT/CSV 包含行号，JSON 包含源文件与行数元数据

#### Scenario: 导出上限

- **WHEN** 可见行超过 100000 行
- **THEN** 只导出前 100000 行并返回 `truncated: true`
- **AND** 前端提示结果被截断

#### Scenario: 无可见行或文件未打开

- **WHEN** 没有可见行或文件不在后端会话中
- **THEN** 不下载空文件，显示错误提示

### Requirement: 带行号复制

系统 SHALL 在日志行右键菜单中提供“复制整行（含行号）”，行号使用物理行号。

#### Scenario: 复制带行号的行

- **WHEN** 用户对某日志行选择“复制整行（含行号）”
- **THEN** 剪贴板内容为 `物理行号 + 行文本`
- **AND** 显示复制成功提示

### Requirement: 实时监视模式导出

系统 SHALL 在实时监视（watch reader）模式下仍能读取可见行内容并完成导出，不得依赖已关闭的 mmap。

#### Scenario: 监视中导出

- **WHEN** 文件处于实时监视状态，用户导出当前可见视图
- **THEN** 导出成功并包含当前可见行
- **AND** 三种格式均可生成内容

### Requirement: 导出一致快照与内容变换

系统 SHALL 在 `session.read_lock` 内收集导出内容，并在收集前后校验 watch baseline。若文件在导出过程中发生变化，返回 `file_view_unavailable`，不得输出新旧内容混合的结果。导出内容 MUST 应用与视图相同的 LOGIC/Transform。

#### Scenario: watch 期间导出一致

- **WHEN** 文件处于 watch 模式，且导出期间发生 append 或轮转
- **THEN** 导出要么基于同一快照完成
- **AND** 要么返回 `file_view_unavailable`
- **AND** 不得混入新旧文件内容

#### Scenario: Transform 图层导出

- **WHEN** 会话启用 LOGIC/Transform 图层
- **THEN** 导出内容与屏幕可见内容一致
- **AND** 被变换屏蔽的原文不出现在导出文件中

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
