# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `layerTree.test.ts`：收集嵌套任意深度后代、忽略未知 id、groupId 成环不挂起。
- [x] 1.2 `useLayerManagement.test.ts`：删除外层文件夹移除全部嵌套后代，保留顶层其它图层；删除孙层不影响父文件夹。
- [x] 1.3 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 新增 `frontend/src/utils/layerTree.ts` 共享子树收集。
- [x] 2.2 `useLayerManagement.ts` 复用工具实现 toggleLayer 级联并新增 removeLayer；返回值暴露。
- [x] 2.3 `App.tsx` 接入 `removeLayer` 作为 `onLayerRemove`。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（right inspector 等）通过。
- [x] 3.4 `openspec-cn validate fix-nested-folder-delete-cascade --strict` 通过并归档。
