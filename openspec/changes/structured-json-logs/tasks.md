# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_json_logs.py`：JSON Lines 检测阈值（≥80% 对象行）、非 JSON/数组行排除、采样上限、编码后文本解析、字段路径提取与深度/数量限制。
- [x] 1.2 新增 `tests/unit/test_json_field_layer.py`：点路径/嵌套/数组下标、各运算符、缺失字段与非法 JSON 行、大小写选项、配置校验；确认 GBK/UTF-16 会话下过滤结果一致。
- [x] 1.3 新增 `tests/unit/test_json_renderer` 对应前端 vitest（`frontend/src/rendering/jsonRenderer.test.ts`）：可见行 key/value 分段、非 JSON 返回空、非法配置不抛错、缓存键稳定。
- [x] 1.4 新增 e2e `tests/e2e/test_json_logs.py`：打开 JSON Lines 文件、字段过滤后仅保留匹配行、移除图层恢复、字段入口生成配置。
- [x] 1.5 运行新增测试确认失败（红）。

## 2. 后端检测与元数据

- [x] 2.1 新增 `backend/loglayer/json_logs.py`：采样检测、字段路径提取、逐行安全解析。
- [x] 2.2 `LogSession` 保存 `json_lines`/`json_field_paths`，`open_file`、`fileLoaded` 与 `/api/file_info` 下发字段；前端类型与 `mergeFileLoaded` 合并。
- [x] 2.3 更新 API/桥接测试覆盖字段下发与默认值。

## 3. 字段过滤图层

- [x] 3.1 新增 `builtin/json_field.py` 的 `JsonFieldLayer`（FILTERING，逻辑过滤）并注册；实现点路径取值与运算符匹配纯函数。
- [x] 3.2 `PipelineWorker` 逻辑过滤分支支持该图层（含编码会话、进度与取消），非 JSON 行不匹配。
- [x] 3.3 如启用预筛，补充「预筛结果与全量解析一致」测试；否则记录基准结论。结论：未启用预筛；100k 行 JSON 过滤本地约 0.19s，由 `benchmark_guard.py` 2.0s 预算护栏覆盖。

## 4. 前端渲染与入口

- [x] 4.1 新增结构化渲染器并注册（元数据与渲染器类型一致），仅解析可见行并复用错误隔离/LRU 缓存。
- [x] 4.2 字段过滤配置表单（ui_schema 自动生成）+ 侧栏字段路径列表入口，点击生成过滤图层配置；纯文本文件不显示或显示为空态。
- [x] 4.3 更新前端测试（StatusBar/Sidebar/Layers 相关既有测试不回归）。

## 5. 性能与文档

- [x] 5.1 为 JSON 字段过滤与可见行渲染增加确定性护栏/基准（含大文件 10 万行 JSON 过滤耗时与可见行解析次数）。
- [x] 5.2 更新 `README.md`、帮助页与文档契约测试，说明 JSON Lines 支持范围与限制（非目标）。

## 6. 验证

- [x] 6.1 `python3 -m pytest -q` 全绿。
- [x] 6.2 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全绿。
- [x] 6.3 e2e light 套件通过。
- [x] 6.4 `ruff check backend tests` 与 `openspec-cn validate structured-json-logs --strict` 通过。
