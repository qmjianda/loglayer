# Tasks

## 1. 验收测试（先红）

- [x] 1.1 handleOpenFileByPath openFile reject 后 loading 清理。
- [x] 1.2 handleOpenFileByPath openFile 返回 false 后 loading 清理。
- [x] 1.3 handleFileActivate openFile reject 后 loading 清理。
- [x] 1.4 目标测试确认先红。

## 2. 实现

- [x] 2.1 统一 clearFileLoading 并接入两条打开路径失败分支。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-open-file-failure-loading --strict` 通过并归档。
