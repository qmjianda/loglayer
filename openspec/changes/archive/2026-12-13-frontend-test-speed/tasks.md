# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/test/workers.test.ts`：CI=4、16→12、8→8、2→4、0→4。
- [x] 1.2 运行 `npx vitest run frontend/src/test/workers.test.ts` 确认失败（红，helper 不存在）。

## 2. 实现

- [x] 2.1 新增 `frontend/src/test/workers.ts`：`resolveMaxWorkers(isCI, cpuCount)`。
- [x] 2.2 `vite.config.ts` 用 `availableParallelism()` 接线。
- [x] 2.3 运行 helper 测试转绿（5 passed）。

## 3. 验证

- [x] 3.1 `npx tsc --noEmit`
- [x] 3.2 `npm run lint` / `npx prettier --check ...` 通过
- [x] 3.3 `npm test`：68 files / 365 tests passed，128.44s（≤180s）
- [x] 3.4 记录实测：4 workers 248.95s；8 workers 149.27s；12 workers 123.08s（旧 360 用例）

## 4. 收尾

- [x] 4.1 `openspec-cn validate frontend-test-speed --strict`
- [x] 4.2 归档变更
