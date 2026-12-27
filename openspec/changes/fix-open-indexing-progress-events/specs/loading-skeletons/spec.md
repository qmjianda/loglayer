# Spec Delta

## ADDED Requirements

### Requirement: 文件打开发出索引进度事件并在失败时清理

宿主 `OpenFile` 在通过参数与访问白名单校验后 MUST 立即发出 `operationStarted(fileId, "indexing")`；校验/索引过程中 MUST 通过 `operationProgress(fileId, "indexing", percent)` 以单调不减且节流（每次至少 5%）的百分比上报进度，并在索引完成后到达 100%，再发出 `FileLoaded`。打开失败、取消或过期提交 MUST 发出 `operationError(fileId, "indexing", error)`，使前端能清除索引进度态并展示错误。进度回调 MUST NOT 改变校验/编码/索引结果。

#### Scenario: 成功打开发送进度并到达 100

- **WHEN** 客户端调用 `OpenFile` 打开合法日志文件
- **THEN** 事件流包含位于 `FileLoaded` 之前的 `operationStarted(indexing)` 与 `operationProgress(indexing)`
- **AND** 进度百分比单调不减且最终为 100

#### Scenario: 打开失败清理索引态

- **WHEN** 客户端调用 `OpenFile` 打开不存在的文件
- **THEN** 事件流先包含 `operationStarted(indexing)`，随后包含 `operationError(indexing)`（带 `fileId` 上下文）
- **AND** 不发出 `FileLoaded`，不建立会话
