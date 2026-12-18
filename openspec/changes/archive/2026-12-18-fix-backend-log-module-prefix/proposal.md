# Proposal

## Why

项目规范要求后端调试/诊断输出统一带 `[Module]` 前缀，便于定位来源与过滤。但后台多个异常/诊断路径直接 `print` 裸文本（缺少前缀）：

- `file_bridge.py`：打开文件异常、sync layers/decorations 异常、session 读取异常、get_lines_by_indices 异常、旧文件清理日志；
- `signal.py`：信号回调异常；
- `utils.py`：目录遍历/列表异常；
- `workers.py`：统计任务异常；
- `builtin/highlight.py`、`builtin/rowtint.py`：正则编译异常。

用户排查日志时无法识别模块来源，也容易被误认为 Python 原始 traceback。

## What Changes

- 为上述所有内部日志补充一致前缀（`[Bridge]`/`[Signal]`/`[Utils]`/`[Stats]`/`[HighlightLayer]`/`[RowTintLayer]`/`[Workspace]`），并统一 `timing` 输出的 `[Timing]` 前缀构造方式。
- 新增 AST 契约测试 `tests/unit/test_log_prefix_convention.py`：扫描 `backend/loglayer`（排除 `cli.py` 用户界面输出与 assets），要求每个 `print` 首参为字符串字面量/f-string 且以 `[` 开头。
- 同步 OpenSpec `backend-logging-convention` 规范。

## Capabilities

### Modified Capabilities

- `backend-logging-convention`（新增）：后端 print 日志必须带 `[Module]` 前缀。

## Impact

- 后端：`bridge/file_bridge.py`、`bridge/signal.py`、`bridge/utils.py`、`bridge/workers.py`、`builtin/highlight.py`、`builtin/rowtint.py`、新增契约测试。
