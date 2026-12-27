# Proposal

## Why

`search-query-correctness` 要求「正则 + 整词 + 大小写」匹配结果与等价 `rg -w` 一致；整词语义为匹配前后均为非词字符（Unicode 字母数字或 `_`）或行首尾。

原生 Rust 在 `LineMatcher::matches_text`、`render.rs` 高亮与 `CompiledTransform` 中先以 `Regex::find_iter` 取左优先匹配，再逐段用 `word_boundary_ok` 过滤。正则 `foo|foobar` 在文本 `foobar` 上 `find_iter` 返回左分支 `foo`（0..3），边界检查因后一个字符 `b` 为词字符而丢弃；`find_iter` 已越过该起点，不会回溯尝试同一位置的更长分支 `foobar`，最终整行被误判为不匹配。旧实现使用 `rg -w -e`（`printf 'foobar\n' | rg -w -e 'foo|foobar'` 命中），重写后搜索/FILTER/HIGHLIGHT/TRANSFORM 在整词正则组合下静默漏匹配。

先红：新增 `search::tests::whole_word_regex_alternation_matches_longer_branch_with_boundaries`（`matches_text("foobar")` 为 false 期望 true）；`render_line_content` 对 HIGHLIGHT `foo|foobar` 整词无段（期望 `(0,6)`）；`TRANSFORM` `foobar` 未替换（期望 `X`）。

## What Changes

- 新增统一整词整体正则 `whole_word_regex_pattern`/`compile_whole_word_wrapper`：`(?:\A|[^\p{Alphabetic}\p{N}_])({base})(?:\z|[^\p{Alphabetic}\p{N}_])`，捕获组 1 为原始匹配；由正则引擎在边界失败时自动回退尝试同位置其它分支。
- `LineMatcher` 在整词+正则模式编译整体正则，`matches_text` 使用 `is_match`；字节/编码路径在该模式解码后走文本匹配；整词字面模式保持既有快速路径。
- `render.rs` 的 `text_matcher` 返回基正则与整词整体正则；`text_matches`（ROWTINT）与 `render_highlight` 使用整体正则，并用 `captures_at` 手动非重叠迭代（允许相邻词共享边界）提取捕获组 1 跨度。
- `CompiledTransform` 在整词+正则模式编译整体正则，并将规范化替换模板数字捕获组整体后移 1（`$0→${1}` 等，命名组不变）；手动替换循环保留边界字符，`captures.expand` 展开用户捕获组。

## Capabilities

### Modified Capabilities

- `search-query-correctness`：正则 + 整词模式下替代分支（左分支更短）必须能回溯到满足词边界的更长分支，搜索/FILTER/高亮/TRANSFORM 行为一致。

## Impact

- 核心引擎：`crates/loglayer-core/src/{search.rs,render.rs,layers.rs}`
- 无协议/前端变化、不改版本号。
