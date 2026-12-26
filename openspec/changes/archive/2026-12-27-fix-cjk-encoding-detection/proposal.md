# Proposal

## Why

`file-encoding-support` 要求自动检测覆盖 GBK、GB18030、Big5、Shift_JIS、EUC-JP、EUC-KR 且短样本/四字节序列正确。按旧验收用例对 Rust `encoding::detect_encoding` 探测发现多处误判：

1. **Shift_JIS 长样本被误判为 GBK**：`chardetng` 正确给出 `Shift_JIS assessed=true`，但 `cjk_sample_score` 只统计 CJK 汉字区间（忽略日文假名），把真实 Shift_JIS 文本解码后的假名视为非 CJK，评价为 `gbk` 并在 `euc-jp/shift_jis` 分支覆盖正确结果。
2. **Big5 短样本被误判为 EUC-JP**：`chardetng` 对短繁体中文（如「中文測試」）猜 `EUC-JP`，旧 `cjk_sample_score` 把 Big5 字节按 EUC-JP 解出的平假名计为合法汉字/无法区分，未纠正为 `big5`；另 Shift_JIS 把 Big5 字节解为半角片假名会因字符数翻倍而占优。
3. **GB18030 四字节序列被标为 GBK**：`encoding_rs::GBK` 能解码 GB18030 四字节字符，且 `had_errors=false`，`detect_encoding` 的 `gbk` 分支未检查样本中的四字节序列，导致 `encoding="gbk"` 代替 `gb18030`（影响严格校验/编码展示/缓存键）。

先红：新增 `encoding::tests::detects_cjk_encodings_across_long_and_short_samples`，初始失败：
- Shift_JIS 长样本返回 `gbk`（期望 `shift_jis`）；
- 修复评分后进一步失败：Big5 短样本返回 `euc-jp`（期望 `big5`）、GB18030 四字节样本返回 `gbk`（期望 `gb18030`）。

## What Changes

- 重写 `cjk_sample_score` 为脚本感知评分：
  - 区分汉字/全角标点（半角片假名范围 FF61-FFDC 不计入）、日文平假名/片假名（小假名必须跟在非元音假名之后，排除「いゅ」等伪日文）、韩文预组合音节（仅常见音节计入，排除中文字节误解码成随机谚文）。
  - 候选按 `(可信字符数, 特征脚本占比>=50%, ASCII 外字符数, 候选优先级)` 比较；Big5 短样本不再被半角假名/EUC-JP 伪日文压过。
- `detect_encoding` 在 `euc-jp/shift_jis` 猜测分支允许用 `cjk_sample_score` 纠正为任意更可信候选（不仅 gbk/gb18030），从而把短 Big5 从 EUC-JP 修正为 big5。
- 新增 `has_gb18030_four_byte_sequence` 顺序解析样本（按 GBK/GB18030 两字节步进避免在尾字节误判），当结论为 `gbk` 且存在四字节序列时升级为 `gb18030`（含 `gbk` 猜测、CJK 评分与 windows 回退各返回路径）。
- 新增核心回归测试覆盖长/短 GBK、Big5、Shift_JIS、EUC-JP、EUC-KR 与 GB18030 四字节样本。

## Capabilities

### Modified Capabilities

- `file-encoding-support`：CJK 编码自动检测必须按真实脚本特征区分 GBK/GB18030/Big5/Shift_JIS/EUC-JP/EUC-KR，短样本与四字节 GB18030 不得误判。

## Impact

- 核心：`crates/loglayer-core/src/encoding.rs`
- 协议/前端无变化、不改版本号。
