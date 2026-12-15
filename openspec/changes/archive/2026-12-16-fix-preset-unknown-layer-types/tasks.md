# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useLayerManagement.test.ts`：
  - registry 非空时，预设中的未知类型不加入；
  - system-managed 图层不加入；
  - HIGHLIGHT/FOLDER 正常加入；registry 为空时旧行为保留。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 applyPreset 在 registry 非空时按类型/系统层过滤。
- [x] 2.2 FOLDER 不受 registry 缺失影响；保持合并/去重语义。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate preset-layer-compatibility --strict` 并归档
