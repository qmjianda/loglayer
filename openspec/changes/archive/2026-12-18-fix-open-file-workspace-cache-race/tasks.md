# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `open_file` 缓存查询期间并发 `set_workspace_dir` 不再导致 open_file 返回 False/`NoneType.execute`（修复前红）。

## 2. 实现

- [x] 2.1 FileBridge 增加 `_workspace_lock`，`set_workspace_dir`/`_ensure_cache`/open_file 缓存段串行化。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过（未改前端，确认无回归）。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-open-file-workspace-cache-race --strict` 通过并归档。
