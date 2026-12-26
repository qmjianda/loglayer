# Spec Delta

## ADDED Requirements

### Requirement: CJK 编码自动检测区分脚本与 GB18030 四字节序列

自动编码检测 MUST 在长/短样本下正确区分 GBK、GB18030、Big5、Shift_JIS、EUC-JP、EUC-KR：日文假名、韩文谚文、汉字与全角标点分别作为对应候选的可信字符，半角片假名范围与不合语法的小假名不得使错误候选占优；含 GB18030 四字节序列的样本 MUST 返回 `gb18030` 而不是 `gbk`。

#### Scenario: 长样本日/韩/繁体与欧日编码

- **WHEN** 分别打开 Big5、Shift_JIS、EUC-JP、EUC-KR 编码的 10 行日志样本
- **THEN** 检测结果分别为 `big5`、`shift_jis`、`euc-jp`、`euc-kr`

#### Scenario: 短 CJK 样本

- **WHEN** 样本为 GBK「中文测试」「错误 ERROR」、Big5「中文測試」、Shift_JIS「エラー」或 EUC-KR「오류」
- **THEN** 检测结果分别为对应编码，不被误判为 GBK/EUC-JP/windows-1252

#### Scenario: GB18030 四字节字符

- **WHEN** 日志包含 `错误 𠀀 中文搜索` 并以 GB18030 编码保存
- **THEN** 自动检测结果为 `gb18030`
- **AND** 不含四字节序列的 GBK 样本仍检测为 `gbk`
