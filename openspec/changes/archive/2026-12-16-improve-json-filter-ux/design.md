# Design

## Context

`InspectorPanel` 顶部属性区固定 `h-56`（224px）并内部滚动；旧实现用固定高度避免切换图层时下方图层列表上下跳动导致鼠标漂移。JSON 字段过滤图层有 4 个字段（`field`/`operator`/`value`/`ignoreCase`），加标签与提示文案在 224px 内需要频繁滚动。文件非 JSON Lines 时过滤器把所有行视为不匹配，界面没有解释。

## Goals / Non-Goals

**Goals:**

- 保留“切换图层不改变配置区边界”的稳定性，同时给输入足够空间且可调整、可记忆。
- 对非 JSON Lines 文件给出清晰的警告与转换示例。
- 图层名称/文档明确 JSON Lines 范围，不误导为多行 JSON 支持。
- 表单对 `exists` 运算符隐藏无效的匹配值输入。

**Non-Goals:**

- 不解析多行格式化 JSON 文档。
- 不新增后端格式嗅探元数据，只复用已有 `jsonLines`。
- 不改变后端过滤语义与性能路径。

## Decisions

### 1. 配置区使用可拖拽分割高度而非内容自适应

点击图层时不自动改变配置区高度，保留稳定边界；将默认高度提高到 320px，范围 clamp 在 160–640px 且不超过容器可用高度的上限。配置区底部增加横向分隔条：

- 鼠标拖拽 `mousedown` + document `mousemove`/`mouseup`，与 `InspectorDock` 宽度拖拽一致；
- 键盘 `ArrowUp`/`ArrowDown` ±16px；
- 双击恢复默认 320px；
- `role="separator"`、`aria-orientation="horizontal"`、`aria-label="调整图层配置区高度"`、`aria-valuenow/min/max`。

高度存放在 `InspectorPanel` 内部状态，通过 `STORAGE_KEYS.inspectorConfigHeight`（owner: `components/InspectorPanel`）持久化。读取使用 `readJson` + normalize：仅接受有限数字并 clamp，其他一律回退默认；只在用户调整时写入，避免无意义写入。拖拽使用容器 `clientHeight` 计算动态上限（jsdom 无布局时回退最大常量）。

### 2. 非 JSON Lines 警告基于已有 `jsonLines` 元数据

在 `InspectorPanel` 选中 `JSON_FIELD`/`JSON_FIELD_HIGHLIGHT` 图层时判断 `activeFile.jsonLines !== true`，渲染独立警告块 `data-testid="json-lines-format-warning"`，包含说明与 `jq -c . input.json > output.jsonl` 示例。不放进 `getLayerConfigIssues`，避免把“环境警告”与“配置错误”混在图层合法性徽标中。

### 3. JSON 字段表单特殊布局

在 `DynamicForm` 对 `JSON_FIELD`/`JSON_FIELD_HIGHLIGHT` 增加专用布局：字段路径整行，运算符与匹配值同行（匹配值 `flex-1`），`operator === 'exists'` 不渲染匹配值字段；高亮图层保留颜色/不透明度行。复用 `InputMapper` 与现有 `aria-label`。

### 4. 命名与文档

- 后端：`JsonFieldLayer.display_name = "JSON Lines 字段过滤"`，`JsonFieldHighlightLayer.display_name = "JSON Lines 字段高亮"`，描述注明只支持每行一个 JSON 对象。
- 前端 `LAYER_SHORT_NAMES` 使用 `JSON Lines 过滤` / `JSON Lines 高亮`。
- `HelpPanel`、`README.md` 同步范围说明与转换提示；`tests/unit/test_json_docs_frontend.py`、`tests/unit/test_json_field_highlight.py` 同步契约。
