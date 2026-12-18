# backend-logging-convention Specification

## Purpose
TBD - created by archiving change fix-backend-log-module-prefix. Update Purpose after archive.

## Requirements

### Requirement: 后端日志统一 [Module] 前缀

`backend/loglayer` 包内除 CLI 用户可见输出（`cli.py`）与静态资产外的所有 `print` 诊断/异常/清理日志 SHALL 以 `[Module]` 前缀开头，形成字符串字面量的 `print` 调用首参 MUST 以 `[` 开头，MUST NOT 存在无参裸 `print()`。

#### Scenario: 异常日志带模块前缀

- **WHEN** `sync_layers`、`sync_decorations`、打开文件、读取会话、统计任务、信号回调或图层正则编译发生异常
- **THEN** 输出以 `[Bridge]`/`[Stats]`/`[Signal]`/`[HighlightLayer]`/`[RowTintLayer]` 等对应模块前缀开头

#### Scenario: 契约测试防回归

- **WHEN** 在 `backend/loglayer` 新增一个未带 `[Module]` 前缀的 `print("xxx")`
- **THEN** `tests/unit/test_log_prefix_convention.py` 失败并报告文件行号与内容
