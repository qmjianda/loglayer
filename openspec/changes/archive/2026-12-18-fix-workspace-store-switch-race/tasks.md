# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `set_workspace_state` 写入期间并发 `set_workspace_dir` 不再返回 False/`NoneType.execute`，切换完成且数据可回读（修复前红）。

## 2. 实现

- [x] 2.1 工作区 store 获取与全部 KV/files/config/书签读写路径在 `_workspace_lock` 内串行化。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过（未改前端，确认无回归）。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-workspace-store-switch-race --strict` 通过并归档。
