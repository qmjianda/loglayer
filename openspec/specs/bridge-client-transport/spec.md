# bridge-client-transport Specification

## Purpose
TBD - created by archiving change bridge-client-transport. Update Purpose after archive.

## Requirements

### Requirement: Bridge HTTP 错误契约

系统 SHALL 对 `bridge_client` 的 REST 请求检查 HTTP 状态与 JSON 解析：非 2xx MUST 抛出带 `status`/`endpoint` 的 `BridgeHttpError`；2xx 但非 JSON MUST 抛出可识别的错误，不得把解析异常泄漏为无上下文错误。

#### Scenario: HTTP 500

- **WHEN** 后端返回 500
- **THEN** 抛出 `BridgeHttpError`，包含 status=500 与 endpoint
- **AND** 不返回空对象或静默失败

#### Scenario: 非 JSON 响应

- **WHEN** 后端返回 200 但 body 不是 JSON
- **THEN** 抛出 `BridgeHttpError`
- **AND** 调用方可区分“传输失败”与“空数据”

#### Scenario: 成功响应

- **WHEN** 后端返回 200 JSON
- **THEN** 返回解析后的对象

### Requirement: bridge_client 导入单一

`useSearch` SHALL 静态导入 `bridge_client` 的搜索导航函数，不得同时保留动态 `import()`；构建产物 MUST NOT 因混合导入产生无效动态拆包警告。

#### Scenario: 搜索导航调用

- **WHEN** `useSearch` 调用 `getSearchMatchIndex` / `getNearestSearchRank`
- **THEN** 使用顶部静态导入
- **AND** `useSearch` 中不存在 `await import('../bridge_client')`
