# Spec Delta

## ADDED Requirements

### Requirement: 非 UTF-8 源锚点按原始字节与上下文重定位

`AnchorRecord`/`ContentAnchor` MUST 保留引文与上下文的原始字节（协议可选十六进制字段，仅非合法 UTF-8 时持久化；旧锚点缺省回退对应文本字节）。`resolve_anchor` 重定位 MUST 按原始字节搜索引文并比较原始上下文字节，不得使用有损 UTF-8 文本替代；非 UTF-8 编码（GBK/GB18030/Big5/Shift_JIS/EUC/EUC-KR/UTF-16 等）日志在文件头插入等造成行号偏移后，书签锚点 MUST 重定位到原内容行而不是误判悬空；工作区持久化重载后 MUST 保持同样重定位能力。内容确实不匹配时仍 MUST 悬空。

#### Scenario: 非 UTF-8 重复引文按上下文重定位

- **WHEN** 原始字节流包含两行相同的非法 UTF-8 字节引文且上下文不同，书签锚定第二行，随后在文件头插入新行
- **THEN** `resolve_anchor` 返回 `Relocated` 且目标为第二行偏移（按原始上下文消歧）

#### Scenario: GBK 书签头部插入后重定位并跨重启持久化

- **WHEN** GBK 日志第 2 行添加书签，文件头插入一行 GBK 文本并触发 `CheckFileWatch`，随后重启宿主重新打开文件
- **THEN** `GetBookmarks` 返回 `lineIndex=2`、`anchor.dangling=false`
- **AND** 锚点包含原始字节十六进制字段且重启恢复后仍重定位到第 3 行（0-based 2）
