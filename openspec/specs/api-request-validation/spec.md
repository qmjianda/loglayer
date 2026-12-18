# api-request-validation Specification

## Purpose
为 LogLayer 本地 REST 写接口定义类型化 JSON 请求体校验契约，确保非法输入在进入业务逻辑前被 FastAPI/Pydantic 统一拒绝并可被 OpenAPI 文档准确描述。

## Requirements

### Requirement: 写接口 JSON 请求体必须声明类型化模型

所有接收 JSON 请求体的 POST/PUT 端点 SHALL 使用 Pydantic 模型声明请求字段；缺少必填字段或字段类型不匹配的请求 MUST 返回 HTTP 422 且不执行端点业务逻辑。可选字段与默认值 MUST 保持既有行为，模型 MUST 忽略未知扩展字段以保持向后兼容。

#### Scenario: 缺少必填字段返回 422

- **WHEN** 客户端向 `POST /api/open_file` 发送仅含 `file_path` 而缺少 `file_id` 的 JSON
- **THEN** 响应状态码为 422 且响应体 `detail` 指出缺失字段，不发生打开文件操作

#### Scenario: 字段类型错误返回 422

- **WHEN** 客户端向 `POST /api/get_lines_by_indices` 发送 `indices` 为字符串而非整数数组的 JSON
- **THEN** 响应状态码为 422

#### Scenario: 数值字段非法返回 422

- **WHEN** 客户端向 `POST /api/search_workspace` 发送 `max_results` 为非数字字符串的 JSON
- **THEN** 响应状态码为 422

#### Scenario: 缺省可选字段保持默认行为

- **WHEN** 客户端向 `POST /api/open_file` 发送 `file_id` 与 `file_path` 且省略 `encoding`
- **THEN** 请求成功打开文件（返回 200 与 `true`）

#### Scenario: 未知额外字段被忽略

- **WHEN** 客户端向 `POST /api/open_file` 发送合法字段并附带未知字段 `extra_field`
- **THEN** 请求按合法请求处理并返回 200 与 `true`

#### Scenario: 仅提供可选字段的导出预览请求可处理

- **WHEN** 客户端向 `POST /api/export_visible_content` 发送 `{"file_id": "missing"}` 且省略 `format` 与 `include_line_numbers`
- **THEN** 响应状态码为 200 并返回业务错误字典而非 422

### Requirement: OpenAPI 文档暴露类型化请求 schema

`GET /openapi.json` 中所有接收 JSON 请求体的 `/api/*` POST/PUT 端点 MUST 通过 `$ref` 引用 `components.schemas` 中的对象模型，模型 MUST 声明字段 `properties`，必填字段 MUST 出现在 `required` 列表中。

#### Scenario: 打开文件端点包含模型 schema

- **WHEN** 客户端获取 `GET /openapi.json` 并查看 `POST /api/open_file` 的 requestBody schema
- **THEN** schema 引用一个对象模型，properties 包含 `file_id`、`file_path`、`encoding`，required 包含 `file_id` 与 `file_path`

#### Scenario: 全部写接口不再使用裸对象请求体

- **WHEN** 遍历 `/api/open_file`、`/api/sync_layers`、`/api/search_ripgrep`、`/api/workspace/state`、`/api/toggle_bookmark`、`/api/export_logs` 等全部接收请求体的写端点
- **THEN** 每个端点的 requestBody schema 均引用带 properties 的模型而非常量空对象或自由字典

#### Scenario: 书签更新端点声明必填字段

- **WHEN** 查看 `POST /api/update_bookmark_comment` 的请求模型
- **THEN** properties 包含 `file_id`、`line_index`、`comment`，required 包含三者

### Requirement: 图层同步 payload 校验与失败原子性

`sync_layers` 与 `sync_decorations` SHALL 拒绝非 JSON 数组、非对象条目或缺少非空 `type` 的 `layers_json` 并返回失败；校验或实例构建失败时 MUST 保持原会话 `layers`、`search_config` 与图层实例不变，不得部分提交。系统托管图层合并 MUST 对非字典旧条目安全跳过。

#### Scenario: 非数组 payload

- **WHEN** 前端向 `sync_layers` 或 `sync_decorations` 传入 `{}` 或 `null`
- **THEN** 调用返回 False
- **AND** 会话原有图层与实例保持不变

#### Scenario: 缺 type 图层条目

- **WHEN** `layers_json` 为 `[{"id":"bad","enabled":true,"config":{}}]`
- **THEN** 调用返回 False
- **AND** 会话原有图层配置与实例不被覆盖或清空

#### Scenario: 合法 payload 兼容

- **WHEN** 传入合法的图层数组（含未知 type 字符串）
- **THEN** 同步按原语义成功，未知 type 被安全忽略

### Requirement: 搜索同步 payload 类型校验与失败原子性

`sync_layers`/`sync_all` 的 `search_json` SHALL 接受空字符串、JSON `null` 或 JSON 对象；对象中 `query` 若存在 MUST 为字符串，`regex`/`caseSensitive`/`wholeWord` 若存在 MUST 为布尔值，`mode` 若存在 MUST 为 `highlight` 或 `filter`。非对象类型、字段类型错误或非法 JSON MUST 返回 False，并在提交前失败，保持会话原有 `layers`、`search_config` 与图层实例不变。

#### Scenario: 非对象 search_json 被拒绝

- **WHEN** 向 `sync_layers` 传入 `"abc"`、`[]`、`[1]`、`123`、`true` 或畸形 JSON 作为 `search_json`
- **THEN** 调用返回 False
- **AND** 会话原有搜索配置、图层配置与实例保持不变

#### Scenario: 字段类型错误被拒绝

- **WHEN** 传入 `{"query": 123}`、`{"query": "ERROR", "regex": "yes"}`、`{"query": "ERROR", "mode": "bogus"}` 等 search_json
- **THEN** 调用返回 False 且不污染会话状态

#### Scenario: 合法搜索 payload 兼容

- **WHEN** 传入空字符串、`null`、`{}` 或含字符串 query、布尔开关与 `highlight`/`filter` 模式的合法对象
- **THEN** 同步按原语义成功
