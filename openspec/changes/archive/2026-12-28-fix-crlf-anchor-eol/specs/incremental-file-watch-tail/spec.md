## ADDED Requirements

### Requirement: 书签行锚点遵循统一行内容语义并跨换行符归一化重定位

书签行锚点的创建 MUST 使用与显示/搜索/导出统一的物理行内容字节（CRLF 行不得包含行尾 `\r`，UTF-16 按码元裁剪），核心与宿主 MUST 共用同一创建实现。锚点解析 MUST 在仅换行符表示变化（CRLF⇄LF，包括 UTF-16 LE/BE）时按逻辑内容与归一化上下文重定位到原内容行，不得误判 `Dangling`：重复行 MUST 以归一化上下文消歧，空行锚点 MUST 可跨 EOL 归一化重定位；旧版已持久化且引文含尾 `\r` 的锚点 MUST 同样可重定位。内容确实不匹配或上下文歧义时仍 MUST 返回 `Dangling`。

#### Scenario: CRLF 行锚点引文不含 CR 且头部插入后重定位

- **WHEN** 文件 `alpha\r\nneedle line\r\nomega\r\n` 第 1 行创建书签锚点，随后文件头插入 `header\r\n`
- **THEN** 锚点引文为 `needle line` 且哈希等于 `needle line`，字节范围不包含行尾 `\r`
- **AND** `resolve_anchor` 在头部插入后返回 `Relocated` 指向新行内容范围，`GetBookmarks` 返回 `lineIndex=2` 且 `anchor.dangling=false`

#### Scenario: CRLF 与 LF 归一化后书签仍重定位

- **WHEN** 打开 CRLF 文件为 `needle line` 行添加书签，文件整体归一化为 LF（或反向 LF→CRLF）并包含头部插入后触发 `CheckFileWatch`
- **THEN** `GetBookmarks` 仍返回重定位后的行号且 `anchor.dangling=false`，引文为 `needle line`
- **AND** 重复行的上下文消歧与空行锚点在同一归一化下仍返回 `Relocated`，旧版引文含尾 `\r` 的锚点亦同

#### Scenario: 内容真实变化仍悬空

- **WHEN** 文件内容被替换为不含原引文的文本
- **THEN** `resolve_anchor` 返回 `Dangling`，不得因 EOL 容错误匹配其他内容
