# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `_start_pipeline` 查询缓存期间并发 `set_workspace_dir` 不再抛 `NoneType.execute`（修复前红）。

## 2. 实现

- [x] 2.1 `_get_cache_store` 与管线缓存 lookup/write、诊断/缓存配置/清理访问在 `_workspace_lock` 内串行化。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过（未改前端，确认无回归）。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-pipeline-cache-store-switch-race --strict` 通过并归档。
