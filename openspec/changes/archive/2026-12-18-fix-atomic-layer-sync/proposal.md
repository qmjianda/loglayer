# Proposal

## Why

`sync_layers` / `sync_decorations` 对前端 `layers_json` 缺少结构校验且先提交状态后构建实例：

- 非数组 JSON（如 `{}`）被当作空图层列表接受（返回 True）并覆盖 `session.layers`；
- 数组项缺 `type` 时在构建实例阶段抛错，但此时 `session.layers` 已被覆盖、`layer_instances/rendering_instances` 已被清空，返回 False 但会话状态已损坏。

## What Changes

- 新增 `_parse_incoming_layers` 校验：必须是对象数组且每项含非空字符串 `type`，否则抛错返回 False。
- `sync_layers` 与 `sync_decorations` 先构建全部新实例，成功后再一次性提交 `session.layers/search_config/实例`，保证失败时原子回滚（不改动旧状态）。
- `_merge_system_layers` 对系统图层做 dict 防御；补参数化回归测试覆盖非法 payload。

## Capabilities

### Modified Capabilities

- `api-request-validation`：补充图层同步 payload 校验与失败原子性契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、新增 `tests/unit/test_layer_sync_atomic.py`。
