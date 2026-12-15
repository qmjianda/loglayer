# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `layerValidation.test.ts`：
  - FILTER / TRANSFORM / TIME_RANGE / JSON_FIELD 使用 `(?i)` 或 `(?P<name>...)` 不返回“正则表达式无效”。
  - HIGHLIGHT / ROWTINT / JSON_FIELD_HIGHLIGHT 使用同样语法仍返回提示（浏览器执行）。
  - 后端图层普通非法 `[` 仍提示。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `regexInvalid(pattern, jsEngine)` 增加引擎参数与已知非 JS 构造检测。
- [x] 2.2 后端图层传 `jsEngine=false`，渲染层保持默认 `true`；JSON 字段过滤与高亮分别处理。
- [x] 2.3 保持未知类型不误报。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-regex-validation-engine --strict` 并归档
