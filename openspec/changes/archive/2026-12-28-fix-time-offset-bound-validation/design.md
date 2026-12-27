# Design

- **共享偏移范围防线**：`valid_timezone_offset_parts` 是偏移合法性的唯一判定，`parse_offset`（边界/通用解析）与 `fast_parse_date_time_at`（ISO/auto 快速解析）共用，避免两处实现再次漂移；合法范围与前端 `isValidIsoBound` 的 `zoneHour <= 23 && zoneMinute <= 59` 对齐。
- **越界偏移语义**：形状完整的偏移（`±HH:MM` / `±HHMM`）若数值越界，视为非法 ISO 时间戳：`parse_datetime_text` 返回 `None`；`extract_iso_timestamp_fast` 返回 `None`；`extract_auto_timestamp_fast` 不产出偏移换算结果，而是继续扫描并按参考解析一致回落（与 `extract_auto_timestamp` 相同）。形状不完整（如 `+2`、`+08:0`）仍按内置正则“时区可选”语义解析为 timestamp 前缀 naive，不改变既有合法前缀行为。
- **前端数值边界**：`TIME_RANGE_FILTER` 边界由后端 `parse_datetime_text` 解析，后者只识别 10/13 位整数 Unix 秒/毫秒；前端 `UNIX_BOUND_PATTERN = /^(?:\d{10}|\d{13})$/` 与之对齐，避免校验通过但后端静默忽略。ISO/US 日期时间、日期与 `Z`/偏移/逗号毫秒校验保持不变。
- **验证策略**：先红测试固定旧缺陷（旧代码解析 `+24:00` 返回偏移后时间、前端对 `123` 返回无问题），修复后运行核心时间/图层测试、前端目标测试与全量门禁；不引入新依赖、不改热路径结构（仅增加两处 O(1) 范围判断）。
