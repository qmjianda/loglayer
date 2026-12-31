## Why

当前对明显二进制的文件（例如 core dump、崩溃转储）直接拒绝转换，只提示“不会创建副本”，用户即使只想把它当普通文件做 `strings -a > out.txt` 式线索提取也无法在 LogLayer 内完成。需要提供保底的可读字符串提取转换，同时保留原有的安全边界：不自动转换、不修改原文件，仅用户显式确认后生成只读 UTF-8 派生副本。

## What Changes

- 新增转换策略 `extract-printable-strings-v1`：忽略编码，按 GNU `strings -a` 默认规则扫描原始字节，提取连续至少 4 个可打印 ASCII 字符（`0x20–0x7E` 与 Tab），每条结果单独成行写入严格合法、无 BOM/NUL 的 UTF-8 派生文本。
- 二进制检查结果不再只是拒绝：`status=binary` 仍不允许直接打开或自动转换，但会返回该兜底策略、`convertible=true` 与快照，前端对话框展示策略说明并在用户点击“创建副本并打开”后执行。
- 提取转换复用现有快照校验、流式分块读取、取消、输出严格校验与原子发布流程；派生记录写入 `policyId=extract-printable-strings-v1` 与 `replacements.extractedStrings/total`，来源可追溯。
- 核心与本地转换服务统一接受新旧两个策略；前端将策略标签改为通用“转换策略”，并调整不可转换时的提示文案。
- **BREAKING**：对 `status=binary` 的检查结果，`convertible` 从 `false` 变为 `true` 且 `policies` 非空（仅开放字符串提取兜底）；仍不会直接打开二进制文件。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `invalid-log-file-conversion`: 二进制文件从“必须拒绝转换”调整为“拒绝直接打开与自动转换，但提供显式确认的可读字符串兜底提取策略”，并定义提取输出语义、流式边界、记录与来源追溯要求。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`（策略常量、二进制检查结果、流式字符串提取器、转换分支与记录）
- 本地宿主：`crates/loglayer-local/src/conversion.rs`（接受新策略）
- 前端：`frontend/src/components/InvalidLogFileDialog.tsx`（通用策略标签与文案）
- 测试：核心/本地单测、前端组件测试、Playwright e2e 增加二进制字符串提取用例
- 协议/生成类型无字段变化；不改版本号
