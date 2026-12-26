# Spec Delta

## ADDED Requirements

### Requirement: 运行时块时间摘要随纯追加增量延续

文件监视提交纯追加（未改写旧末行）时，会话内已有的块时间摘要缓存（`auto`/`unix`）MUST 保留并增量扩展：保留旧末块之前的摘要块，仅重算旧末块（其字节范围随追加增长）与新增块，扩展结果 MUST 与对同一新版本全量 `build_chunk_time_summaries` 逐块一致；补全未换行末行（`touched_last_line`）、截断、替换、重写 MUST 清空缓存。

#### Scenario: 纯追加后摘要保留且与全量重建一致

- **WHEN** 已对多块大文件建立 `"auto"` 块时间摘要缓存，文件尾部追加带时间戳的新行并提交监视刷新
- **THEN** 会话摘要缓存仍包含 `"auto"` 条目
- **AND** 扩展后的摘要与对新源全量构建的摘要逐块相等

#### Scenario: 补全未换行末行清空缓存

- **WHEN** 原文件末尾无换行，追加文本补全该末行（`touched_last_line=true`）并提交刷新
- **THEN** 会话时间摘要缓存被清空，交由后续查询重新构建

#### Scenario: 非追加变化清空缓存

- **WHEN** 监视检测到截断、替换或重写
- **THEN** 时间摘要缓存被清空
