# Tasks

## 1. 验收测试（先红）

- [x] 1.1 更新 `frontend/src/rendering/registry.test.ts`：ROWTINT 默认 opacity=20 输出 `rgba(..., 0.2)`、显式 opacity 生效、数字字符串/越界夹取、非 hex 颜色保留（不匹配仍为空）；先运行确认失败（红）。

## 2. 实现

- [x] 2.1 `frontend/src/rendering/registry.ts` 的 ROWTINT 渲染器解析 opacity（默认 20、夹取 0–100）并把 hex 颜色转为 rgba。
- [x] 2.2 非法/缺失颜色与 opacity 安全降级，不抛错。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 转绿；`npm test` 全量通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-rowtint-opacity --strict` 并归档
