# Tasks

## 1. 验收测试（先红）

- [x] 1.1 后端 `tests/unit/test_json_logs.py`：字段值 Top-N/频次排序/类型格式化/跳过对象数组与空/超长值/上限边界/非 JSON 空；`tests/integration/test_api_endpoints.py` 断言 `/api/file_info` 返回 `jsonFieldValues`。
- [x] 1.2 前端 `InspectorJsonFields.test.tsx`：展开/收起候选值、点击值回调、无值/无回调不显示展开按钮；`InspectorPanel.test.tsx`：点击候选值生成 equals 图层；`useFileManagement.test.tsx`：合并与清空 `jsonFieldValues`；`tests/e2e/test_json_logs.py`：展开候选值并点击过滤。先确认失败（红）。

## 2. 实现

- [x] 2.1 `json_logs.detect_json_lines` 收集字段 Top-5 标量值（上限 80 字符、跳过对象数组/空）；`JsonLinesInfo` 增加 `field_values`。
- [x] 2.2 `session`/`file_bridge` 保存并下发 `jsonFieldValues`（含变更比较与编码/监视重检）。
- [x] 2.3 前端元数据合并、`InspectorJsonFields` 候选值展开与回调、`InspectorPanel` 生成 equals 过滤；更新 README/HelpPanel。

## 3. 验证与收尾

- [x] 3.1 目标 pytest/vitest 先红后绿；`python3 -m pytest -q` 与 `npm test` 全绿；相关 e2e 通过
- [x] 3.2 `ruff check backend tests tools`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate add-json-field-value-suggestions --strict` 并归档
