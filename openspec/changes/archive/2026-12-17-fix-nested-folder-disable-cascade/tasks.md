# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useLayerManagement.test.ts`：关闭/开启外层文件夹递归级联所有后代 enabled。
- [x] 1.2 后端单测：嵌套文件夹外层 disabled 时 `_sync_layers` 不构建孙层实例；全启用/孤儿层保持原行为。
- [x] 1.3 `FilterBar.test.tsx`：祖先文件夹 disabled、子过滤层 enabled 时不显示过滤 chip。
- [x] 1.4 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 `useLayerManagement.toggleLayer` 递归收集后代并级联 enabled。
- [x] 2.2 `LayersPanel` 使用 `isLayerEffectivelyEnabled` 计算视觉禁用态；`FilterBar` 过滤掉祖先禁用的层。
- [x] 2.3 新增 `backend/loglayer/layer_state.py` 并在 `file_bridge.py` 四处层实例构建入口接入。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（right inspector/filter bar 等）通过。
- [x] 3.4 `openspec-cn validate fix-nested-folder-disable-cascade --strict` 通过并归档。
