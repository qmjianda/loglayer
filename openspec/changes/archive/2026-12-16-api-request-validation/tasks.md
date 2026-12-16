# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/integration/test_api_validation.py`：缺必填字段/字段类型错误/数值字段非法均返回 422。
- [x] 1.2 在测试中覆盖可选字段默认值、未知额外字段兼容与合法打开文件流程。
- [x] 1.3 在测试中断言 OpenAPI 中全部接收 JSON 请求体的写端点引用带 properties/required 的组件模型。
- [x] 1.4 运行 `python3 -m pytest tests/integration/test_api_validation.py -q` 确认失败（红）。

## 2. 请求模型与端点迁移

- [x] 2.1 在 `backend/loglayer/cli.py` 定义全部请求模型并保持既有默认值/可选语义（`FileWatchRequest` 归并到模型区）。
- [x] 2.2 替换 21 个 `dict = Body(...)` 端点签名为类型化模型并改为属性访问，保持路径白名单与业务调用参数不变。
- [x] 2.3 运行 `tests/integration/test_api_validation.py`、`tests/integration/test_access_security.py`、`tests/integration/test_api_endpoints.py` 确认变绿。

## 3. 全量验证与收尾

- [x] 3.1 运行 `python3 -m pytest -q`、`ruff check backend tests` 全部通过。
- [x] 3.2 运行相关前端测试与 `npm test`（接口字段未变但确认无回归）。
- [x] 3.3 运行 `openspec-cn validate api-request-validation --strict`。

## Workflow follow-up

- 在最终验证通过后归档该变更并同步主规范。
