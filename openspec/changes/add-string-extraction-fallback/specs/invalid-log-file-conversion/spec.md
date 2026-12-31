## MODIFIED Requirements

### Requirement: 非法文本与二进制文件识别

后端在打开文件及切换编码时 MUST 对完整内容执行严格校验，识别无法解码的字节序列以及解码得到的 NUL，并将可转换的损坏文本与明显非文本的二进制文件区分开；不得仅因原始字节包含 NUL 就误判 UTF-16 等合法文本。对明显二进制文件 MUST 拒绝直接打开与自动转换，不得在用户显式确认前生成派生文件或会话；但检查结果 MUST 提供显式确认的“提取可读字符串”兜底转换策略（`extract-printable-strings-v1`），使用户可在确认后生成只读文本派生副本。

#### Scenario: 含非法字节或 NUL 的损坏日志

- WHEN 日志文件在受支持编码下存在非法字节序列或解码后含 NUL，但整体仍呈文本结构
- THEN 后端将其识别为可转换的非法日志文件并返回明确原因与位置/数量信息

#### Scenario: 二进制文件不直接打开但提供兜底提取策略

- WHEN 用户打开明显非文本的二进制文件
- THEN 系统拒绝直接打开，不进入分析会话，也不自动转换
- AND 检查结果 status 为 binary、convertible 为 true，并提供 `extract-printable-strings-v1` 策略与快照
- AND 在用户显式确认前不创建派生文件

### Requirement: 后端流式生成合法派生文本

经用户确认后，后端 MUST 从未修改的源文件流式读取并按确认策略生成一份新的派生文本日志文件：对非法文本的替换策略 MUST 将非法字节与解码 NUL 确定性地转换为文本字符，输出为严格合法且不含 NUL 的无 BOM UTF-8 文本，并保留已有的行边界与正常文本内容。转换 MUST 有界内存执行，返回的策略与预览结果 MUST 与最终派生内容一致，并记录派生文件的来源引用、源版本信息、编码、策略、替换计数与输出完整性校验。

#### Scenario: 有损转换生成可分析文件

- WHEN 用户确认按默认策略转换含非法字节和 NUL 的日志
- THEN 系统生成一份严格合法、无 NUL 的新文本文件，其非法字符替换结果与确认时的策略/预览一致，并返回包含来源信息与替换计数的转换记录

#### Scenario: 大文件分块边界

- WHEN 待转换日志较大且非法字节或编码字符跨越读取分块边界
- THEN 转换结果与一次性读取转换结果相同，且转换过程内存占用不随文件大小线性增长

## ADDED Requirements

### Requirement: 二进制文件可读字符串兜底提取

对被判定为二进制（二进制签名或二进制内容占比判定）的文件，检查结果 MUST 提供转换策略 `extract-printable-strings-v1`（`convertible=true`、`policyId` 指向该策略）。用户确认后，后端 MUST 仅读取确认快照的截止前缀原始字节（忽略文本编码），提取连续至少 4 个可打印 ASCII 字节（`0x20..=0x7E` 与 Tab `0x09`，换行、回车、NUL、控制字符及 `>= 0x80` 字节均为分隔符）的片段，每条片段单独成行并以 `\n` 结尾写入派生文件，效果等价于 `strings -a` 默认参数；不足 4 字节的片段 MUST 丢弃。派生输出 MUST 为严格合法、无 BOM/NUL 的 UTF-8 文本，转换过程 MUST 有界内存、支持取消、跨读取分块边界结果与整段一致，并复用快照校验与原子发布规则。转换记录 MUST 写入 `policyId=extract-printable-strings-v1`、`replacements.extractedStrings` 与 `replacements.total`（均为提取条数），保留源文件不变并可由派生文件追溯来源；无任何可提取片段时 MUST 生成合法的空派生文件。

#### Scenario: 二进制文件确认后提取可读字符串

- WHEN 二进制文件含内嵌可打印片段（如 `hello-token`、`abcd`、短片段 `ab` 与 NUL/非可打印字节）
- THEN 检查结果 status 为 binary 且提供 `extract-printable-strings-v1` 策略
- AND 用户确认后生成的派生文件仅包含长度至少 4 的可打印片段，每条一行（含 Tab/空格按原样保留），严格合法 UTF-8 且无 BOM/NUL
- AND 原文件字节保持不变，记录 `policyId`、`extractedStrings` 与输出哈希

#### Scenario: 提取跨分块边界与取消清理

- WHEN 可打印片段跨越 1MiB 流式读取分块边界，或转换在开始/流式读取期间被取消
- THEN 跨块片段完整合并且不重复/不截断，输出与整段扫描一致
- AND 取消时返回 Cancelled 并清理临时与派生产物，不留下半成品
