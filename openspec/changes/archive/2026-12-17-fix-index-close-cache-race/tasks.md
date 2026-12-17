# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增确定性回归：`fileLoaded` 回调内同步 `close_file` 后，工作区 cache 仍有 1 条索引缓存且无写缓存错误。
- [x] 1.2 运行确认失败（红）。

## 2. 实现

- [x] 2.1 `_on_indexing_finished` 将 cache/hash/memory 写入提前到 `fileLoaded.emit` 之前，emit 后使用捕获值启动后台写回。

## 3. 验证

- [x] 3.1 目标 pytest 与 `test_cache_workspace.py` 连续多次稳定通过。
- [x] 3.2 全量 pytest、ruff、前端门禁通过。
- [x] 3.3 `openspec-cn validate fix-index-close-cache-race --strict` 通过并归档。
