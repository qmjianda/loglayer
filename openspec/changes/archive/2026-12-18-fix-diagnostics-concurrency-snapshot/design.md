# Design

## Context

会话状态由 API 线程池（open/close/sync）与管线/索引 worker 并发读写，`LogSession` 提供 `read_lock` 保护提交点。诊断接口是只读旁路，不应因主流程并发修改而失败。

## Decisions

- 使用 `list(self._sessions.items())` 复制条目：CPython 下字典条目列表构造在持有 GIL 时一次完成，避免 Python 层逐次迭代检查版本号触发 `RuntimeError`（与 `get_open_file_ids` 既有做法一致）。
- 每个会话在 `with session.read_lock:` 内读取 `path`、`workers.get("pipeline")`、`search_matches`、`visible_indices`，将可空数组引用存入局部变量后只计算一次 `len()`；避免检查与 `len` 之间属性被更换。
- `timing` 用 `dict(timing)` 复制；即使 worker 在复制后继续更新原字典，序列化阶段读取的是稳定副本。
- 保持响应 JSON 结构与字段不变，兼容现有 DebugOverlay/E2E。

## Risks

- 低风险：仅改变诊断读取的同步方式；逐会话短时持锁，无嵌套锁与反向锁顺序，不影响管线提交/关闭路径。
