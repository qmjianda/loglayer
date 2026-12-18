# Design

## Context

规范（AGENTS.md）要求所有调试输出带统一 `[Module]` 前缀；存量多数 print 已遵守，但 13 处异常/清理路径遗漏，且没有自动校验导致新代码容易继续遗漏。

## Decisions

- 选择与文件职责一致的模块名：Bridge/Signal/Utils/Stats/HighlightLayer/RowTintLayer/Workspace。
- 不修改 `cli.py` 的用户可见命令行输出（如启动地址、frontend 提示），它们不是模块调试日志。
- `timing()` 保持输出字段与 `[Timing] <stage> ...` 格式，仅将前缀从列表首项合并到 f-string 开头，便于契约扫描。
- 新增 AST 契约测试：遍历包内 .py，检查 `print` 首参常量/JoinedStr 开头为 `[`，并禁止裸 `print()`；`cli.py` 与 `assets` 排除。

## Risks

- 低风险：仅日志文案前缀变化；未发现测试断言这些旧字符串。
