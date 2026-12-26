# Proposal

## Why

时间过滤使用的手写快速时间戳提取器（`time::extract_*_timestamp_fast`）与旧实现内置正则语义不一致，导致合法日志时间戳被误判：

1. **多空白分隔符**：旧 `TIMESTAMP_PATTERNS` 的日期/时间分隔使用 `\s+`（如两个空格或 tab），快速解析器仅接受单个空格（`b[i+10]`）。`standard`/`iso` 模式完全匹配失败；`auto` 模式则退化匹配到后面的 `HH:MM:SS`，将 2024 年日志解析成 1900-01-01，时间范围过滤结果错误。
2. **未锚定正则匹配**：旧正则允许时间戳从较长数字串尾部开始（如 `12024-01-15 10:30:45` 匹配 `2024-01-15 10:30:45`）；快速扫描器整段跳过数字串，既漏掉年份日期，又把后续时间降级为 1900 年时间。
3. **US 格式**同样只接受单个空格，未按 `\s+` 处理多空白。

先红：新增 `time_index::tests::fast_timestamp_extraction_accepts_whitespace_runs_and_resyncs_after_digit_prefix`，初始失败：`"2024-01-15  10:30:45 INFO double space"` 在 auto 下返回 `1900-01-01T10:30:45`（期望 `2024-01-15T10:30:45`）。

## What Changes

- `time.rs::fast_parse_date_time_at`：按需解析 `YYYY-MM-DD` 后，`iso` 仅接受 `T`；`standard` / `auto` 接受任意连续 ASCII 空白分隔；US 解析同步接受空白分隔（`\s+` 语义）。
- `extract_auto/iso/standard_timestamp_fast`：数字串后跟 `-`、`/`、`:` 时从该数字串尾部按所需位数回退起点（年份 4 位、月份 2 位、小时 2 位），与未锚定正则一致；保留原有 Unix 10/13 位候选与时间-only 回退顺序。
- 不改变正则模式、块时间摘要格式键与过滤比较语义；保持单遍 O(n) 字符扫描，不新增逐行分配。

## Capabilities

### Modified Capabilities

- `time-filter-layer-config`：`auto`/`standard`/`iso`/`unix` 快速提取需与内置时间戳格式语义一致（多空白、未锚定时间戳）。

## Impact

- 核心：`crates/loglayer-core/src/time.rs`、`crates/loglayer-core/src/time_index.rs`
- 协议/前端无变化、不改版本号。
