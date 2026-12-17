# Design

## Context

`_sync_layers` 先 `session.layers = next_layers` 并清空实例列表，再遍历 `l_conf["type"]` 构建实例；异常被外层 catch 后返回 False，但状态已部分修改。`incoming = json.loads(...)` 也未校验是否为 list，空对象 `{}` 会通过 `_merge_system_layers`（系统层 loop 为空）并直接作为图层列表提交。

## Decisions

- `_parse_incoming_layers(layers_json)`：`json.loads` 后要求 `list`、每项 `dict`、`type` 为非空字符串；否则 `ValueError`。
- 同步方法先在局部列表构建实例，全部成功后才提交 session 字段；失败时旧 session 状态保持不变。
- `delete`/`sync_decorations` 保持仅构建渲染层实例的既有语义，不额外实例化处理层。
- 不改变合法 payload（含未知 type 字符串）的兼容行为（create_layer_instance 返回 None 时忽略）。

## Risks

- 对历史上发送非数组/缺 type payload 的异常调用方，由静默接受/部分修改改为返回 False，符合接口契约预期。
