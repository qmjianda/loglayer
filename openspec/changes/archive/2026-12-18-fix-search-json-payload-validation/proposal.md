# Proposal

## Why

`sync_layers` 只显式校验 `layers_json`，`search_json` 直接 `json.loads` 后提交到会话：

- 非对象类型（`[]`、`"abc"`、`123`、`true`）未显式拒绝：`[]` 竟返回 True 写入会话，其余依赖 `compute_query_hash` 的 `AttributeError` 偶然失败且报错语义模糊；
- 对象字段类型错误（`query: 123`、`regex: "yes"`、`mode: "bogus"`）返回成功并污染 `session.search_config`，搜索静默失效或行为不符；
- 非法 search payload 与图层不匹配时未形成统一的“先校验后提交”契约。

## What Changes

- 新增 `FileBridge._parse_incoming_search(search_json)`：空/null 归一化为 None；否则必须为 JSON 对象，`query` 为字符串、`regex`/`caseSensitive`/`wholeWord` 为布尔、`mode` 为 `highlight`/`filter`。
- `_sync_layers` 在哈希计算、实例构建与会话提交之前调用该校验；非法 payload 抛 `ValueError` 走既有原子失败路径，保持 `layers`/`search_config`/实例不变并返回 False。
- 扩展 `tests/unit/test_layer_sync_atomic.py` 覆盖 12 类非法 search payload 的原状态保持。

## Capabilities

### Modified Capabilities

- `api-request-validation`：补充搜索同步 payload 的类型校验与失败原子性契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/unit/test_layer_sync_atomic.py`。
