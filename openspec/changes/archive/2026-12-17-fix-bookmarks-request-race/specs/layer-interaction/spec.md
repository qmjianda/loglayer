# Spec Delta

## ADDED Requirements

### Requirement: 书签异步加载请求竞态约束

书签加载 SHALL 只应用当前激活文件、当前 generation 且最新一次请求的结果；旧文件或同一文件较早请求的迟到响应 MUST NOT 覆盖较新书签/预览，也 MUST NOT 提前关闭加载态。切换到无文件时 SHALL 清空书签与预览并关闭加载态。

#### Scenario: 同一文件重复刷新乱序返回

- **WHEN** 同一文件先后发起两次书签加载请求，第二次先返回新书签、第一次后返回旧书签
- **THEN** 界面保留第二次请求的书签与预览
- **AND** 旧响应被丢弃

#### Scenario: 切换文件后旧请求不关闭新文件加载态

- **WHEN** 文件 A 请求未完成时切换到文件 B（B 请求进行中），A 的响应随后返回
- **THEN** 文件 A 的响应被丢弃
- **AND** 文件 B 的 isLoading 保持为 true 直到 B 自身请求结束

#### Scenario: 切换到无文件清理状态

- **WHEN** 当前激活文件变为 null
- **THEN** 书签与预览清空且 isLoading 关闭
- **AND** 在途旧请求返回后不再写入状态
