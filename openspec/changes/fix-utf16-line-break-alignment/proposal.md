# Proposal

## Why

UTF-16 LE/BE 的行分隔符是两字节码元（`0A 00` / `00 0A`），但 `source.rs::find_break` 对两字节分隔符在字节流任意偏移上搜索：

- 相邻码元的高低字节可能拼出伪换行：如 UTF-16BE 的 `U+4E00`（`4E 00`）紧跟 `U+0A10`（`0A 10`），奇数偏移处出现 `00 0A`；UTF-16LE 的 `U+0A10`（`10 0A`）紧跟 `U+4E00`（`00 4E`），奇数偏移出现 `0A 00`；
- 合法 UTF-16 日志会被在 UTF-16 码元中间错误切行，行数、行文本解码与行读取全部错乱（违反 `file-encoding-support`「统一解码与行边界语义」）。

先红：新增 `source::tests::utf16_line_breaks_must_be_code_unit_aligned`：UTF-16BE `一 + U+0A10 + \n ok\n` 解析出 3 行（期望 2 行，行0文本为 `一\u{0A10}`）。

## What Changes

- `find_break` 对两字节行分隔符（UTF-16）按 2 字节码元对齐步进查找（起始偏移奇数时对齐到下一偶数偏移），其余长度保持原逻辑。
- 新增 UTF-16 LE/BE 伪换行边界回归测试（验证行数与原始行字节长度/解码文本）。
- 不改变字节行索引布局、分块边界语义与编码检测；不新增分配。

## Capabilities

### Modified Capabilities

- `file-encoding-support`：UTF-16 行分隔符只允许出现在码元对齐偏移，不得被跨码元字节组合误切。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`
- 协议/前端无变化、不改版本号。
