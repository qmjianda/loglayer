# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/styles/typography.test.ts`：扫描非测试 `.ts/.tsx` 的 `text-[Npx]`，断言 N >= 11 且不含 `text-[8px]`/`text-[9px]`/`text-[10px]`。
- [x] 1.2 同测试断言 `frontend/src/index.css` 的 `body, html` 字体栈包含 `PingFang SC`、`Microsoft YaHei`、`Noto Sans SC`。
- [x] 1.3 运行 `npx vitest run frontend/src/styles/typography.test.ts` 确认失败（红）。

## 2. 字体栈与字号升级

- [x] 2.1 更新 `frontend/src/index.css` 的 `body, html` 字体栈加入中文回退；验证字体栈测试通过。
- [x] 2.2 将非测试源码中的 `text-[8px]`/`text-[9px]`/`text-[10px]` 替换为 `text-[11px]`，`text-[11px]` 替换为 `text-[12px]`；验证字号契约测试通过。
- [x] 2.3 抽查关键组件（UnifiedPanel、InspectorPanel、SearchPanel、StatusBar）升级后的类名与格式，确保无意外替换。

## 3. 全量验证与收尾

- [x] 3.1 运行目标测试（绿）、`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。
- [x] 3.2 运行 `openspec-cn validate design-system-typography --strict` 并归档变更，更新主规范。

## Workflow follow-up

- 后续独立变更处理浅色主题硬编码色收敛与组件/弹窗可访问性。
