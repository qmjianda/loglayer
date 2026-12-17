# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增：延迟后台缓存写回在工作区切换后不向新工作区 cache 写入 ws1 文件条目。
- [x] 1.2 `test_workspace_cache_isolated` 移除固定 sleep，改用确定性等待 helper 覆盖后台写回落盘。
- [x] 1.3 运行新增/修改测试确认失败（红，至少新用例失败且 flaky 参与）。

## 2. 实现

- [x] 2.1 `_on_indexing_finished` 捕获 cache 实例并传给 `_write_cache`。
- [x] 2.2 `_write_cache` 校验传入 cache 仍为当前实例，使用 target_cache 写入。
- [x] 2.3 `SqliteMetadataCache.put` / `enforce_limit` 在连接已关闭时安全返回。

## 3. 验证

- [x] 3.1 目标 pytest 连续多次稳定通过（含 `test_cache_workspace.py`、`test_cache_consistency.py`）。
- [x] 3.2 全量 pytest、ruff 通过；前端 tsc/lint/format:check/build/vitest 保持通过（无前端改动）。
- [x] 3.3 `openspec-cn validate fix-cache-workspace-write-race --strict` 通过并归档。
