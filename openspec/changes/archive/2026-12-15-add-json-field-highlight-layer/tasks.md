# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_json_field_highlight.py`：注册为 builtin/frontend rendering 层、schema 字段与默认值（equals/#ef4444/20）、出现在渲染分类。
- [x] 1.2 新增 `frontend/src/rendering/jsonFieldHighlightRenderer.test.ts`：equals/contains/regex/exists/gt/lt、嵌套与数组下标、忽略大小写、类型不符/非 JSON/非法配置 no-op、默认/显式 opacity 与颜色、LRU 缓存复用。先运行确认失败（红）。

## 2. 实现

- [x] 2.1 后端新增 `JsonFieldHighlightLayer` 并注册 `JSON_FIELD_HIGHLIGHT`。
- [x] 2.2 抽取 `rendering/color.ts`，ROWTINT 复用；新增 `jsonHighlightRenderer.ts` 并注册渲染器。
- [x] 2.3 前端类型枚举与简称补齐；更新 README/HelpPanel。

## 3. 验证与收尾

- [x] 3.1 目标测试转绿；`python3 -m pytest -q` 与 `npm test` 全绿
- [x] 3.2 `ruff check backend tests tools`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate add-json-field-highlight-layer --strict` 并归档
