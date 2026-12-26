# 语义对拍报告（任务 2.14 / 5.5）

对拍 harness：`crates/loglayer-core/tests/parity_harness.rs`，随 `cargo test --workspace` 在 CI 运行；另含核心单测的 fixture 对拍。旧 Python 实现已移除，本 harness 使用独立参考扫描/解析实现作为 oracle（搜索逐行参考、过滤 AND 交集、时间解析、JSON 字段谓词、GBK/UTF-8 解码、渲染 token 期望）。

| 维度 | 对拍 fixture/场景 | 结果 |
| --- | --- | --- |
| 搜索 | 字面量/大小写/整词/正则/Unicode/缺失/反转 | 一致（0 diff） |
| 过滤 | FILTER/LEVEL/RANGE/JSON_FIELD/TIME_RANGE_FILTER 及 AND 组合 | 一致（0 diff） |
| 搜索+过滤 | highlight 与 filter 模式可见集交集 | 一致（0 diff） |
| 时间过滤 | 块摘要快路径 vs 全量扫描（含缺失/乱序时间戳） | 一致（0 diff） |
| JSON 字段 | equals/contains/exists/gt/lt/数组下标/字面点键 | 一致（`layers::tests::*` + harness） |
| 编码 | UTF-8/UTF-16/GBK 等索引/搜索/过滤 | 一致（0 diff） |
| 渲染段 | HIGHLIGHT/ROWTINT/LEVEL/JSON_STRUCTURED/JSON_FIELD_HIGHLIGHT 段范围与 style_token | 一致（0 diff；含 UTF-8 字节→UTF-16 索引映射前端单测） |
| 增量更新 | 追加/同大小改写/截断/轮转 | 与全量重算一致（`watch.rs`/`plan.rs`） |

已知差异清单：无。失败时 harness 输出 `semantic parity diff [case]` 及 expected/actual 详情。
