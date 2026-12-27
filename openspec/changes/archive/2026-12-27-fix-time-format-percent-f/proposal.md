# Proposal

## Why

`time-range-filtering` 规范要求自定义 `TIME_RANGE` 的 `format` 按 Python strptime 语义解析，`%f` 按小数秒语义解析。但 Rust `time::parse_with_format` 仅把 `.%f`/`,%f` 近似翻译为 chrono `%.f`，未复现 Python `%f` 语义：

- `.%f` 翻译为 chrono `%.f` 后字面点被移除，输入缺少小数部分也解析成功（Python 要求字面点 + 1..6 位数字）；
- chrono `%.f` 接受 7+ 位小数并截断到纳秒（Python `%f` 最多 6 位，7 位应拒绝）；
- 裸 `%f` 保留为 chrono 数值 `%f`，把 1..6 位数字当作纳秒整数值而非右补零到微秒（`123` 得 123ns，Python 得 123000ns / 123µs）。
- `,%f` 通过逐个替换逗号候选实现，语义脆弱。

先红：新增 `time::tests::parse_with_format_percent_f_matches_python_microseconds`，`2024-01-15 10:30:45.1234567` 在 `%Y-%m-%d %H:%M:%S.%f` 下初始返回 `Some(...123456700)`（期望 `None`）。

## What Changes

- `parse_with_format` 改为使用线程局部缓存的 `FormatPlan`：`%f` 统一翻译为 chrono 6 位定宽 `%6f`（保留格式中的字面点/逗号），`%z` 翻译为 `%#z`，`%%` 等转义保持不变。
- 格式含 `%f` 时，用与 Python `_strptime.TimeRE` 对齐的指令正则定位每个 `%f` 捕获（`[0-9]{1,6}`），将捕获的数字右补零到 6 位后再交给 chrono 严格解析；缺失小数、超过 6 位、字面分隔符不符均解析失败。
- 正则/格式计划按格式串预编译缓存（上限 128，线程局部），避免逐行重复编译；无 `%f` 格式仍走原 chrono 严格路径。
- 新增核心单测覆盖 1/6/7 位小数、缺失小数、带时区 7 位、逗号格式、裸 `%f` 与紧凑相邻指令；新增 TIME_RANGE 图层单测验证过滤集成。

## Capabilities

### Modified Capabilities

- `time-range-filtering`：自定义格式 `%f` 严格遵循 Python strptime 的 1..6 位小数右补零到微秒语义，拒绝缺失小数与超长小数。

## Impact

- 核心引擎：`crates/loglayer-core/src/time.rs`、`crates/loglayer-core/src/layers.rs`
- 无协议/前端变化、不改版本号。
