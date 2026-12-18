# Design

## Context

`set_workspace_dir` 持有 `FileBridge._workspace_lock` 后会关闭旧 `WorkspaceStore` 并重建。工作区存储 API 此前在锁外使用 `_current_workspace_store` 返回的 `store` 引用，造成“取引用→并发切换关闭连接→使用已关闭连接”的 TOCTOU 竞态；`WorkspaceStore` 内部锁只能串行化单次调用与 close，无法阻止已取得引用在 close 后执行。

## Decisions

- `_get_workspace_store` 与 `_current_workspace_store` 均使用 `with self._workspace_lock`（RLock，允许同线程从 set_workspace_dir/API 方法重入）。
- 每个公开工作区存储 API 方法及书签归档/持久化/恢复路径在 `try` 内以 `with self._workspace_lock:` 包裹“获取 store + 读写 + 提交”，使 `set_workspace_dir` 必须等待操作完成后再关闭旧连接；
- 锁只覆盖毫秒级 SQLite 读写，不覆盖布局渲染/文件索引/管线计算；不新增锁顺序（`set_workspace_dir` 不获取会话锁，书签路径虽有会话访问但无反向持锁等待 workspace_lock 之外的会话锁），无死锁环路。
- Windows/并发 SQLite 仍由 WorkspaceStore 自身 `_lock` 保护单连接，本次在桥接层补齐跨连接生命周期的串行化。

## Risks

- 低风险：工作区读写本就串行执行；锁粒度小，不阻塞索引/搜索。既有路径重定位、清理、破坏恢复与新增并发测试覆盖。
