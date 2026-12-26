# Proposal

## Why

时间戳解析 `time::parse_offset` 在处理输入尾部时区后缀时，无条件按固定字节偏移切片（`&trimmed[n - 6..]` / `&trimmed[n - 5..]`），之后才判断该位置是否为 `+`/`-`。当输入包含非 ASCII 文本且字节长度落入切片条件（例如 `"中文x"` 的 `n-6=1`，或合法日期时间后跟空格+中文 `"2024-01-15 10:30:45 中文"` 的 `n-5=21`）时，会在 UTF-8 字符中间切片直接 panic，导致时间图层配置或日志行时间解析任务崩溃（`TIME_RANGE_FILTER` 边界、`TIME_RANGE` 自定义格式、`parse_with_format` 等均经该路径）。

先红：新增 `time::tests::non_ascii_text_never_panics_time_parsing`，初始在 `crates/loglayer-core/src/time.rs:31` 触发 `start byte index 1 is not a char boundary; it is inside '中'`。

## What Changes

- 重写 `time::parse_offset`：完全在字节数组上检查 `Z`/`±HH:MM`/`±HHMM` 后缀，仅当确认尾部为 ASCII 时区标记后才按字节切片截取基础时间文本，彻底消除非 ASCII 输入触发 UTF-8 边界 panic 的路径；合法 `+08:00`/`+0800`/`Z` 偏移解析行为保持不变。
- 新增 `time::tests::non_ascii_text_never_panics_time_parsing` 回归测试（纯非 ASCII、合法时间+中文后缀、`parse_with_format`、紧凑/冒号偏移）。
- 顺手修正 `time_format_key` 的过时注释（反映 iso/standard/unix/auto 四态）。

## Capabilities

### Modified Capabilities

- `time-filter-timezone`：时间戳解析对任意非 ASCII 输入必须安全返回 None 而非 panic，同时保持合法时区偏移解析语义。

## Impact

- 核心：`crates/loglayer-core/src/time.rs`、`crates/loglayer-core/src/time_index.rs`（仅注释）
- 协议/前端无变化、不改版本号。
