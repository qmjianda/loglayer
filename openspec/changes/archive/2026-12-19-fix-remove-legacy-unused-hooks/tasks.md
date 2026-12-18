# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `legacyHooksGuard.test.ts`：修复前 2 例均失败（废弃文件存在、barrel 仍导出）。

## 2. 实现

- [x] 2.1 删除 7 个未使用 legacy hook 文件并清理 `hooks/index.ts` 导出。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-remove-legacy-unused-hooks --strict` 通过并归档。
