# Design

## Context

`backend/loglayer/cli.py` 的路由直接使用 `data: dict = Body(...)` 并手工 `data["..."]` / `data.get(...)` 取值；唯一例外是 `FileWatchRequest(BaseModel)`。FastAPI 对 Pydantic 模型参数自动生成 OpenAPI schema、执行 422 校验与类型转换。前端 `bridge_client.ts` 按既有字段名发送 JSON，其中部分字段可能省略（如 `encoding`、`search_json`、`folder_path`）。

## Goals / Non-Goals

**Goals:**
- 全部 21 个 JSON 请求体端点具备明确 Pydantic 请求模型，非法输入 422，不改变合法请求行为。
- 保持字段命名（snake_case）、默认值与可选性语义，兼容现有前端与 e2e 脚本。
- OpenAPI 文档可准确描述请求体。

**Non-Goals:**
- 不定义响应模型、不统一错误响应结构。
- 不改 GET 查询参数校验与端点业务逻辑。
- 不修改前端调用格式或接口路径。

## Decisions

1. **在 `cli.py` 集中定义请求模型（靠近路由定义之前）**
   - 模型按端点语义命名（`OpenFileRequest`、`SetFileEncodingRequest`、`SyncLayersRequest`、`SyncDecorationsRequest`、`LinesByIndicesRequest`、`SearchRipgrepRequest`、`SearchWorkspaceRequest`、`FileIdRequest`、`ListDirectoryRequest`、`SaveWorkspaceConfigRequest`、`PutWorkspaceStateRequest`、`PutWorkspaceFilesRequest`、`RemoveWorkspaceFileRequest`、`CacheConfigRequest`、`WorkerConfigRequest`、`ToggleBookmarkRequest`、`UpdateBookmarkCommentRequest`、`ExportLogsRequest`、`ExportVisibleContentRequest`，并保留已有 `FileWatchRequest`）。
   - 字段默认值与现有 `data.get(...)` 完全一致：
     - `encoding: str | None = None`、`search_json: str | None = None`、`folder_path: str | None = None`、`path: str = ""`、`key: str = ""`、`value: str = ""`、`files: list[dict[str, Any]] = Field(default_factory=list)`、`cache_size_mb: int = 2048`、`max_workers: int = 4`、`format: str = "txt"`、`include_line_numbers: bool = True`。
   - `export_logs` 将 `file_id` 与 `output_path` 设为必填（原逻辑缺失会返回失败字典，属错误调用）；`export_visible_content` 保持 `file_id: str = ""` 默认以兼容“无会话返回错误字典”的预览语义。
   - 备选：对每个字段使用 `Field(...)` 严格约束（ge/le/min_length）——会改变既有宽松输入行为，本次不做。

2. **端点直接接收模型参数并读取属性**
   - 例如 `def open_file(data: OpenFileRequest):`，FastAPI 自动把整个请求体绑定到模型；无需 `Body(...)` 包装。
   - 白名单路径检查等副作用保持在校验之后：非法请求在进入端点前由 FastAPI 返回 422，不会触发 `_require_allowed_path` 或 bridge 调用。
   - 请求模型默认 `extra='ignore'`，未知字段被忽略，避免旧前端/脚本附带额外字段时被打回。

3. **测试策略（ATDD）**
   - 新增 `tests/integration/test_api_validation.py`：缺字段/错类型/非法数值 422；可选默认值与未知字段兼容；OpenAPI `/openapi.json` 中 21 个端点（及已有 `check_file_watch`）requestBody schema 引用带 properties 的模型，必填字段出现在 required。

## Risks / Trade-offs

- [把原本可省略字段误设为必填造成前端 422] → 逐端点按原 `data[...]`（必填）与 `data.get(...)`（可选）语义映射，并用合法请求兼容测试覆盖。
- [FastAPI 自动把模型参数识别为嵌套 body 字段] → 单参数 Pydantic 模型即整个 body；集成测试校验实际 HTTP 行为。
- [Pydantic 对 int 字段接受数字字符串的宽松转换] → 保持默认宽松模式，测试只断言明显非法类型（如非数字字符串、字符串代替数组）返回 422。

## Migration Plan

1. 先写 `tests/integration/test_api_validation.py` 并运行确认失败（红）。
2. 在 `cli.py` 新增模型并替换 21 个端点签名与取值访问。
3. 运行新测试、全量 pytest、ruff 与 e2e 相关断言确认兼容。
4. 回滚：请求模型仅影响校验与读取方式，可通过回退 `cli.py` 恢复；无数据迁移。
