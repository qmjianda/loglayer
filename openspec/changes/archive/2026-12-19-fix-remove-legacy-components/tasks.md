# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `legacyComponentGuard.test.ts`：修复前文件存在断言失败（1 failed / 1 passed）。

## 2. 实现

- [x] 2.1 删除 `InspectorPresets.tsx`、`common/ContextMenu.tsx` 及 `common/ContextMenu.test.tsx`。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-remove-legacy-components --strict` 通过并归档。
