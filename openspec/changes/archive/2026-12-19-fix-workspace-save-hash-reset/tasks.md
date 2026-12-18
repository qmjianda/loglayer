# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useWorkspaceConfig.restore.test.ts` 新增跨工作区相同会话哈希用例：A 恢复后切 B 打开同文件，saveConfig 应调用 `saveWorkspaceConfig('/project/sub', ...)`（修复前调用 0 次失败）。

## 2. 实现

- [x] 2.1 工作区 auto-load effect 开头重置 `lastSavedHashRef.current = ''`。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-workspace-save-hash-reset --strict` 通过并归档。
