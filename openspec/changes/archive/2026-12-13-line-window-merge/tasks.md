# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/utils/lineWindow.test.ts`：null 跳过、`start` 偏移、保留已有键。
- [x] 1.2 同文件：超上限按中心裁剪、未超上限不裁剪。
- [x] 1.3 同文件：完整/短包/含 null 判定。
- [x] 1.4 运行测试确认失败（红，模块不存在）。

## 2. 实现

- [x] 2.1 新增 `frontend/src/utils/lineWindow.ts`：`mergeLineWindow`、`applyLineWindow`、`isCompleteLineWindow`。
- [x] 2.2 `LogViewer.tsx` 主预取与缺口补拉改用统一函数，删除重复 Map/裁剪代码。
- [x] 2.3 运行测试转绿（5 passed）。

## 3. 验证

- [x] 3.1 `npx tsc --noEmit`
- [x] 3.2 `npm run lint` / `npm run format:check`
- [x] 3.3 `npm test` 全绿（69 files / 370 tests，120.95s）
- [x] 3.4 `npm run e2e` 58 passed（221.08s，含 `test_prefetch_holes`）

## 4. 收尾

- [x] 4.1 `openspec-cn validate line-window-merge --strict`
- [x] 4.2 归档变更
