# Design

## Context

`FileBridge._retire_worker` 已具备停止、断开信号、等待回收 zombie worker 的能力；`_start_pipeline` 使用了它，但 `sync_decorations` 直接覆盖 dict 引用，旧 worker 未被 stop/disconnect。同时 `_start_pipeline` 退役后未从 dict 删除引用。

## Decisions

- `sync_decorations` 在合法 payload 校验与实例构建完成、提交 `session.layers/rendering_instances` 后执行 `_retire_worker(session.workers.pop("stats", None))`，再按条件启动新 worker；校验失败仍保持既有原子性。
- `_start_pipeline` 使用 `pop` 退役 pipeline/stats，避免会话残留已退役 worker 引用。
- 测试以 `is_cancelled()` 与对象身份断言旧 worker 已退役、新 worker 替换，覆盖单次与连续 4 次同步。

## Risks

- 低风险：仅生命周期清理；合法同步行为与统计结果不变。
