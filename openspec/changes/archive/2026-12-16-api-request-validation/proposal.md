# Proposal

## Why

`backend/loglayer/cli.py` 中仍有 21 个写接口使用裸 `dict = Body(...)` 接收请求体（仅 `/api/check_file_watch` 使用了 Pydantic 模型）。这导致非法或缺字段请求绕过校验进入业务代码（易变成 500/静默 False），OpenAPI 文档缺少请求体 schema，也偏离项目"REST 用 Pydantic BaseModel"的代码规范。

## What Changes

- 为全部 21 个接收 JSON 请求体的 POST/PUT 端点定义 Pydantic 请求模型：`open_file`、`set_file_encoding`、`sync_all`、`sync_layers`、`sync_decorations`、`get_lines_by_indices`、`search_ripgrep`、`search_workspace`、`close_file`、`list_directory`（POST）、`save_workspace_config`、`workspace/state`（PUT）、`workspace/files`（PUT）、`workspace/files/remove`、`cache_config`、`worker_config`、`toggle_bookmark`、`clear_bookmarks`、`update_bookmark_comment`、`export_logs`、`export_visible_content`。
- 端点改为读取模型属性，保持现有字段名、默认值与响应语义；Pydantic 默认忽略未知字段以兼容旧客户端。
- 缺少必填字段或字段类型错误的请求返回 FastAPI 422 校验错误，且不进入业务逻辑。
- 新增集成验收测试：422 校验、可选字段/默认值兼容、OpenAPI 请求体 schema 断言。

## Capabilities

### New Capabilities

- `api-request-validation`: 本地 REST 写接口的 JSON 请求体类型化校验契约、422 错误语义与 OpenAPI schema 可见性。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/cli.py` 新增请求模型并替换 21 处 `dict = Body(...)` 处理。
- 测试：新增 `tests/integration/test_api_validation.py`。
- 兼容性：合法请求与默认值行为不变；原本容忍缺字段后返回 `False`/错误字典的调用现在会得到 422（属于本次规范化的预期行为）。
- 不影响前端调用（前端已按既定字段发送）、依赖或持久化格式。
