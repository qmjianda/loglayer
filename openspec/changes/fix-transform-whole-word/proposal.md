# Proposal

## Why

`CompiledTransform::compile` 用 `format!(r"\\b(?:{pattern})\\b")` 在正则层实现 TRANSFORM/REPLACE 的 `wholeWord`，而 `\\b` 的词边界语义是“前后字符一个词一个非词”：

- 匹配首/尾为非词字符时（如 `.log`、`ERROR!`），若紧邻字符是非词（空格/行首/行尾），`\\b` 不成立 → 合法整词完全不替换；
- 反过来紧邻词字符时（如 `foo.log` 的 `.log`、`ERROR!MORE` 的 `ERROR!`），`\\b` 恰在词/非词交界处成立 → 词内片段被错误替换；
- 与旧实现 `(?<!\\w)(?:pattern)(?!\\w)` 及搜索/FILTER/渲染层的 `word_boundary_ok`（前后均非词字符）语义不一致。

先红：新增 `layers::tests::transform_whole_word_uses_unicode_word_boundaries_for_punctuation_and_cjk`：`find=".log" wholeWord` 对 `"a .log file"` 初始输出不变（期望 `"a X file"`）。

## What Changes

- `search.rs` 公开统一 `word_boundary_ok(content, start, end)`（前后字符均非 `is_word_char`），`render.rs` 复用同一实现。
- `CompiledTransform` 保存 `whole_word` 标志；正则不再包裹 `\\b`，`apply` 在整词模式下用 `Regex::replace_all` 闭包逐个匹配检查 `word_boundary_ok`，仅边界合法时用 `Captures::expand` 展开规范化替换模板（保留 `$1`/`${name}`/`$$` 与回退），否则原样保留匹配文本。
- 覆盖首尾非词字符、紧邻词字符误替换、CJK 相邻、全角标点边界及整词正则捕获组引用；不改变非整词路径与匿名化 IP 替换。

## Capabilities

### Modified Capabilities

- `per-tab-search`：整词匹配在 TRANSFORM/REPLACE 替换中同样使用统一 Unicode 词边界并保留捕获组替换语义。

## Impact

- 核心：`crates/loglayer-core/src/search.rs`、`render.rs`、`layers.rs`
- 协议/前端无变化、不改版本号。
