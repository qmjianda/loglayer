# Tasks

## 1. 验收测试（先红）

- [x] 1.1 前端 `InspectorPanel.test.tsx` 增加：非 JSON Lines 文件选中 JSON 过滤/高亮显示格式警告（含 `jq -c` 示例），JSON Lines 文件不显示。
- [x] 1.2 前端 `InspectorPanel.test.tsx` 增加：配置区分隔条 separator 语义、键盘调整、范围 clamp、双击复位、切换图层高度稳定；存储脏数据（非法 JSON/非数字/缺失字段/越界）回退默认值。
- [x] 1.3 前端 `DynamicForm` 测试：JSON 字段表单 `exists` 隐藏匹配值、切换运算符恢复输入、标签可访问。
- [x] 1.4 更新后端/文档契约测试期望（图层名称、帮助页与 README 的 JSON Lines 范围说明）。
- [x] 1.5 运行新增测试确认失败（红）。

## 2. 文案与警告

- [x] 2.1 后端 JSON 字段过滤/高亮图层 `display_name` / `description` 标明 JSON Lines 范围；前端 `LAYER_SHORT_NAMES` 同步。
- [x] 2.2 `InspectorPanel` 对非 JSON Lines 文件选中 JSON 字段图层显示警告（含 `jq -c` 转换示例）。
- [x] 2.3 更新 `HelpPanel.tsx`、`README.md` 支持范围与转换说明。

## 3. 配置区布局与表单

- [x] 3.1 `utils/storage.ts` 登记 `inspectorConfigHeight` key（单一所有者）。
- [x] 3.2 `InspectorPanel` 配置区改为可拖拽/键盘调整高度、双击复位、高度持久化与脏数据 normalize；默认 320px、clamp 160–640px 且不超容器上限；切换图层不改变高度。
- [x] 3.3 `DynamicForm` 为 `JSON_FIELD` / `JSON_FIELD_HIGHLIGHT` 提供紧凑布局，`exists` 隐藏匹配值。

## 4. 验证

- [x] 4.1 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全绿。
- [x] 4.2 `python3 -m pytest -q`、`ruff check backend tests` 全绿。
- [x] 4.3 相关 e2e（JSON 日志与检视台）通过或说明环境限制。
- [x] 4.4 `openspec-cn validate improve-json-filter-ux --strict` 通过并归档变更。
