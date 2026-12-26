# Spec Delta

## ADDED Requirements

### Requirement: 派生输出完整性校验跨块哈希一致

转换完成前对派生输出的严格 UTF-8 校验与 SHA-256 复核 MUST 在任意 64KiB 读取分块边界下保持每字节恰好计入一次：多字节 UTF-8 字符（包括替换字符 U+FFFD/U+2400）跨块时必须拼接完整后校验并哈希，不得重复或遗漏；文件末尾残留不完整 UTF-8 序列、BOM、NUL 或非法 UTF-8 MUST 仍判定为输出无效并清理产物。

#### Scenario: 多字节字符跨 64KiB 边界

- **WHEN** 派生输出前 65535 字节为 ASCII，随后中文字符或替换字符 U+FFFD（3 字节）恰好横跨 65536 字节读取边界
- **THEN** 转换校验成功并返回 `ok`，输出文件内容与预期逐字节一致
- **AND** 不出现 `converted output hash mismatch`

#### Scenario: 末尾不完整序列仍拒绝

- **WHEN** 派生输出末尾存在不完整 UTF-8 序列（如单独 0xE4）
- **THEN** 校验失败为 `OutputInvalid` 并清理临时/已发布产物

#### Scenario: BOM/NUL/非法 UTF-8 仍拒绝

- **WHEN** 输出包含 BOM、NUL 或非法 UTF-8 字节
- **THEN** 校验失败为 `OutputInvalid`
