# bridge-client-transport Specification

## Purpose
TBD - created by archiving change bridge-client-transport. Update Purpose after archive.

## Requirements

### Requirement: 类型化 RPC 传输错误契约

系统 SHALL 使前端类型化 RPC 客户端明确区分连接中断、协议帧/解析错误、服务端业务错误、取消与过期结果；传输或解析失败 MUST 返回带稳定分类与请求/方法上下文的结构化错误，不得静默返回空数据，也不得把底层异常泄漏为无上下文的普通错误。

#### Scenario: 连接中断

- **WHEN** 请求进行中连接断开且无法完成
- **THEN** 客户端返回连接中断分类的结构化错误并携带请求标识
- **AND** 不返回空结果伪装成功

#### Scenario: 损坏的协议帧或解析失败

- **WHEN** 服务端返回无法解析或不符合协议形状的载荷
- **THEN** 客户端返回协议错误分类并包含方法/请求上下文
- **AND** 调用方可区分传输失败与空数据

#### Scenario: 服务端错误与取消

- **WHEN** 服务端返回非法输入、不可用或请求被取消
- **THEN** 客户端得到对应错误分类及结构化上下文
- **AND** 取消与过期结果不会作为普通错误打扰用户

### Requirement: 前端单一 RPC 客户端导入

搜索导航及所有业务请求 SHALL 通过同一生成的类型化 RPC 客户端静态调用，不得同时保留旧 `bridge_client` 的 REST/WS 路径或混用动态 `import()`；构建产物 MUST NOT 因混合导入产生无效动态拆包警告。

#### Scenario: 业务调用统一走 RPC 客户端

- **WHEN** 前端执行搜索导航、书签导航、行窗口读取或工作区命令
- **THEN** 均经同一类型化客户端与生成类型完成调用

#### Scenario: 无混合导入拆包告警

- **WHEN** 执行前端构建与静态检查
- **THEN** 不存在对旧客户端与动态导入的混用
- **AND** 构建产物不出现无效动态拆包警告

### Requirement: 建连等待期间支持 AbortSignal 立即取消

RPC 客户端 `call` 在等待 WebSocket 建连（首次连接或自动重连）期间若 `AbortSignal` 触发 abort，MUST 立即以 `RpcClientError` 的 `cancelled` 分类拒绝，MUST NOT 等待建连完成/超时，也 MUST NOT 在随后建连成功时发送该请求帧；`cancelled` 错误 MUST NOT 被包装为 `connection_lost`。建连完成与发送请求帧之间的竞态窗口内已 abort 的请求同样 MUST 不发送。

#### Scenario: 等待建连期间 abort

- **WHEN** 客户端发起 `call({kind:"ping"}, {signal})` 触发建连，socket 尚未 open 时调用 `controller.abort()`
- **THEN** `call` 立即以 `kind="cancelled"` 拒绝
- **AND** 随后 socket open 时不发送任何 request 帧（`sent` 为空）

#### Scenario: 建连完成后正常请求保持不变

- **WHEN** 未取消的请求等待建连成功
- **THEN** 正常发送请求帧并解析服务端响应；既有断线重连与超时行为保持不变
