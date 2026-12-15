# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_json_field_paths.py`：
  - `{"k8s.pod":"api-1"}`、`{"nested":{"a.b":2}}`、`{"a.b":{"c":1}}`、`{"a":{"b":1},"a.b":2}` 的解析优先级。
  - 数组下标与字面键组合：`items.0.k8s.pod`。
  - 采样路径/候选值包含字面点号键，空键不生成路径。
  - `JsonFieldLayer` 对字面点号键的 equals/gt/exists 过滤。
- [x] 1.2 前端 `jsonFieldHighlightRenderer.test.ts`：字面点号键、嵌套字面键、数组下标、字面键优先。先确认失败（红）。

## 2. 实现

- [x] 2.1 后端 `resolve_field` 最长字面前缀匹配；空键采样跳过。
- [x] 2.2 前端 `resolveField` 同步同一算法。
- [x] 2.3 README 字段路径说明补充字面点号键。

## 3. 验证与收尾

- [x] 3.1 目标 pytest/vitest 先红后绿；全量 pytest 与 `npm test` 通过
- [x] 3.2 `ruff`、`tsc`、`lint`、`format:check`、`build` 通过
- [x] 3.3 `openspec-cn validate fix-json-field-dotted-keys --strict` 并归档，主规范纳入同一 PR
