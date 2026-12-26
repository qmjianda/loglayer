# bridge-client-transport Delta

## REMOVED Requirements

### Requirement: Bridge HTTP 错误契约
**Reason**: REST/HTTP JSON 传输被单一类型化 RPC 取代，不再以 HTTP 状态码作为前端唯一错误来源。
**Migration**: 由本文件新增的“类型化 RPC 传输错误契约”约束，保留错误可识别与可分类处理的能力。

### Requirement: bridge_client 导入单一
**Reason**: 旧 `bridge_client` 被生成类型化客户端取代。
**Migration**: 由“前端单一 RPC 客户端导入”约束。

## ADDED Requirements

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
