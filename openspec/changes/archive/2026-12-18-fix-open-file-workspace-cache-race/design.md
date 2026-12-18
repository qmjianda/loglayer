# Design

## Context

`set_workspace_dir` 会关闭旧 `SqliteMetadataCache` 并替换 `self._cache`/`_cache_store`。FastAPI 同步端点在线程池并发执行，`open_file` 与自动保存触发的 `save_workspace_config`/`workspace/state` 可能同时运行。此前仅有 `SqliteMetadataCache` 内部锁保护单条查询，但连接关闭发生在缓存对象之外，导致“检查/使用缓存后连接被关闭”的 TOCTOU 竞态。

## Decisions

- 在 `FileBridge.__init__` 初始化 `self._workspace_lock = threading.RLock()`（需在首次 `_ensure_cache()` 之前）。
- `set_workspace_dir` 整个切换流程（关闭旧缓存、重建 `_cache_store`、迁移 workspace store）持锁；`_ensure_cache` 也持同一可重入锁。
- `open_file` 成功解析编码后，在锁内执行“无工作区时初始化工作区 + `_ensure_cache` + `_update_json_metadata` + 读取 `cache.get_offsets`”，随后释放锁继续缓存命中/索引流程；锁内不获取会话锁，不与环境现有锁顺序构成环路（`set_workspace_dir` 不获取会话锁）。
- 取缓存前保存局部引用并对 `None` 防御，避免异常路径空引用。

## Risks

- 低风险：锁仅覆盖工作区/缓存元数据操作，`get_offsets` 为内存 LRU 或 SQLite 单行查询（毫秒级）；不覆盖长耗时索引/管线计算。新增确定性并发测试与既有缓存/打开测试覆盖。
