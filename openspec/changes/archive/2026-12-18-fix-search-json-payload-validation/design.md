# Design

## Context

`_sync_layers` 先解析图层与搜索配置再构建实例并提交。原实现 `json.loads(search_json)` 无形状校验，错误要等到 `compute_query_hash` 或运行期访问 `.get` 才暴露，且部分错误配置在返回 True 后被写入会话。

## Decisions

- `_parse_incoming_search` 静态方法集中校验：`""`/None → None；JSON `null` → None；其余必须是 dict；`query` 存在时必须是 str；`regex`/`caseSensitive`/`wholeWord` 存在时必须是 bool；`mode` 存在时必须是 `"highlight"` 或 `"filter"`。未知扩展字段忽略（与 Pydantic 模型向后兼容策略一致）。
- 校验放在 `_parse_incoming_layers` 之后、哈希计算与会话赋值之前；`json.JSONDecodeError`/`ValueError` 由既有 `except Exception` 捕获并返回 False，保留原有 `operationError`/状态恢复事件。
- 既有 `{}`（无搜索配置）、`null`、空字符串与合法完整配置语义不变。

## Risks

- 低风险：仅收紧非法输入；合法前端载荷（字符串 query、布尔开关、highlight/filter 模式）全部兼容，既有搜索模式一致性/缓存/集成测试覆盖。
