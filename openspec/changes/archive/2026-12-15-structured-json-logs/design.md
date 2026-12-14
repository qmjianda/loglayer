# Design

## Context

现有日志行统一经 `line_content`/`LineReader` 按会话编码解码成字符串；过滤图层分 `NativeFilterLayer`（ripgrep）与 `FilterLayer`（Python 逻辑）两类，由 `PipelineWorker` 在后端执行；渲染层（`RenderingLayer`）只注册元数据，前端 `renderWithIsolation` + `ruleEngine` 计算高亮段，并带 LRU 缓存。工作区层配置按通用图层 JSON 持久化，无需为 JSON 过滤单独设计存储。

## Goals / Non-Goals

**Goals:**

- 对大文件中的 JSON Lines 自动识别并可选按字段过滤；不支持的非法行/非 JSON 行行为明确。
- 浏览器端只解析可见行，保持 DOM 虚拟滚动与 O(可见行) 渲染开销。
- 复用现有图层/渲染器/持久化协议，不新增平行机制。

**Non-Goals:**

- 不实现完整 JSONPath、聚合统计、字段倒排索引或跨文件字段分析。
- 不改变现有纯文本搜索、级别统计与时间过滤规则。

## Decisions

### 1. 检测放在后端并随文件元数据下发

新增 `backend/loglayer/json_logs.py`：

- `detect_json_lines(sample_lines)`：忽略空行，前 200 行中 ≥80% 能解析为 JSON object（顶层 `dict`）则判定为 JSON Lines；数组/标量行不算。
- 采样复用会话编码解码（`LineContentView` 的读取路径），不重复实现编码逻辑。
- 检测结果在 `open_file`/`fileLoaded`/`/api/file_info` 增加 `jsonLines: bool` 与采样字段路径 `jsonFieldPaths: string[]`（仅展示用，限制数量与深度）；默认 false，纯文本文件无额外解析开销。

### 2. 字段过滤实现为后端逻辑过滤图层

新增 `JsonFieldLayer(FilterLayer)`（`builtin/json_field.py`）：

- 配置：`field`（点路径，支持转义点号可后置）、`operator`（`equals`/`contains`/`regex`/`exists`/`gt`/`lt`）、`value`、`ignoreCase`。
- 逐行 `json.loads` 后按路径取值：非 JSON 行、路径缺失、类型不符（如 `gt` 遇到字符串）不匹配；数组下标可作为路径段（`items.0.id`）。
- 管线执行：`PipelineWorker` 逻辑过滤分支逐行读取解码后的行（ripgrep 在首段按 `--encoding` 转码输出 UTF-8），`JsonFieldLayer.filter_line` 保持纯函数便于单测。
- 性能：逐行仅调用一次 `json.loads`（非 JSON 行以 `{` 前缀快速拒绝）；10 万行 JSON 过滤本地约 0.19s，由 `benchmark_guard.py` 的 2.0s 预算护栏约束；后续如出现更慢场景再考虑预筛。
- 注册沿用图层注册门面，工作区/预设持久化无需改动。

### 3. 前端结构化渲染使用独立纯函数渲染器

在 `frontend/src/rendering/` 新增 `jsonRenderer`：

- 可见行内容已是解码后的字符串；渲染器自行 `JSON.parse`，非 JSON 或解析失败返回空结果（不影响原行显示）。
- 输出 key/value 高亮 segments，复用 `renderWithIsolation` 错误隔离与现有 LRU 缓存；无全量解析、无新增常驻内存。
- 字段过滤配置表单由 `ui_schema` 自动生成；额外在侧栏提供字段路径列表入口，数据来自文件元数据的采样字段，点击后预填图层配置。

### 4. 兼容与回退

- 纯文本文件 `jsonLines=false`：渲染器对非 JSON 行返回空结果，字段过滤图层仅显式添加后生效。
- 检测误判时用户仍可正常查看/搜索原始行；字段过滤图层可随时移除，行为与普通过滤层一致。
- 编码文件在解码后字符串上解析，GBK/UTF-16 与 UTF-8 行为一致。

## Risks

- 逐行 `json.loads` 在百万级文件上成本较高：通过预筛、worker 进度、超时/取消沿用现有管线机制控制；先以基准数据决定是否需要更激进优化。
- 采样阈值可能把少量 JSON 混排日志判为 JSON Lines：字段过滤按行判定，非 JSON 行不会误匹配，渲染器也逐行回退。
- 字段路径展示涉及敏感值：只展示字段路径不展示值样本，避免把 token/密码写入工作区配置。
