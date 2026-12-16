# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/styles/designSystem.test.ts`：校验 `@theme inline` 语义 Token 覆盖源码全部 `theme-*` 类名、遗留变体自定义类已迁移。
- [x] 1.2 同测试校验深/浅主题弱化文字、浅色语义色、日志行号对比度均不低于 4.5，CSS 与 `theme.ts` 明暗基础 Token 一致。
- [x] 1.3 同测试校验 `frontend/index.html` 的 `<html lang="zh-CN">`。
- [x] 1.4 运行 `npx vitest run src/styles/designSystem.test.ts`（frontend root）确认失败（红）。

## 2. 语义主题 Token 接入与遗留类迁移

- [x] 2.1 在 `frontend/src/index.css` 增加 `@theme inline` 映射 `theme-*` 语义颜色，移除重复手写 `theme-*` 普通类；验证构建产物包含变体与透明度修饰样式。
- [x] 2.2 迁移 `DynamicUI/InputMapper.tsx`、`SearchInput.tsx` 等处的遗留变体/未定义颜色类为语义类或主题变体；验证对应测试通过且无遗留匹配。

## 3. 对比度与语言元数据

- [x] 3.1 调整 `frontend/src/index.css` 深/浅主题 `--fg-muted`、浅色语义色与日志/基础 Token 值；验证对比度测试通过。
- [x] 3.2 同步 `frontend/src/theme.ts` 的 `DARK_THEME` / `LIGHT_THEME` / 深色 `LOG_VIEWER_COLORS.GUTTER_TEXT`；验证 Token 一致性测试通过。
- [x] 3.3 将 `frontend/index.html` 的 `<html lang>` 改为 `zh-CN`；验证语言元数据测试通过。

## 4. 全量验证与收尾

- [x] 4.1 运行目标测试（绿）、`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。
- [x] 4.2 检查 `dist` 产物 CSS 已生成 `hover:bg-theme-hover`、`placeholder:text-theme-muted`、`bg-theme-accent`、`bg-theme-base/40` 等样式。
- [x] 4.3 运行 `openspec-cn validate design-system-foundation --strict` 并归档变更，更新主规范。

## Workflow follow-up

- 在后续独立变更中处理字号体系/组件原语与浅色主题硬编码色收敛。
