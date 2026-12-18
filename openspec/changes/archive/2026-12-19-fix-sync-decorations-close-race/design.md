# Design

## Context

`sync_layers`/`search_ripgrep`/读取路径均使用 `session.read_lock`；`close_file -> session.close()` 也在该锁内置 `closed=True` 并清空句柄。`sync_decorations` 遗漏此锁，形成“关闭后继续写会话并启动 stats worker”的竞态；机械切换到 30 分钟巡检中与 #100-#102 同类后端口径。

## Decisions

- 在 `sync_decorations` 获取会话后 `with session.read_lock:`，锁内检查 `session.closed` 和 `_sessions.get(file_id) is session`，再调用 `_sync_decorations_locked`。
- 锁覆盖实例构建、session 字段提交、旧 worker 退役、缓存清理、信号发射与新 worker 启动，确保 `close_file` 无法插入中间状态；锁内不获取 `_workspace_lock`，保持既有锁顺序不产生环。
- 仅同步化既有逻辑，不改变成功/失败返回值和 payload 语义。

## Risks

- 低：与既有 session.close/sync_layers 使用同一 RLock；并发回归测试验证互斥，全量 pytest/ruff 与相关 e2e 覆盖无回归。
