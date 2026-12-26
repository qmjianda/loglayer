# time-index-append-reuse Specification

## Purpose
TBD - created by archiving change time-index-append-reuse. Update Purpose after archive.

## Requirements

### Requirement: 时间索引只读新增行扩展

`TimeRangeIndex` SHALL 支持 append-only `extend`：从旧 `total_lines` 扫描到 reader 当前 `line_count`，MUST NOT 重新读取旧行；扩展后查询结果 MUST 与同 reader 全量重建逐行一致。

#### Scenario: 只读新增行

- **WHEN** 索引已覆盖前 N 行，reader 扩展到 N+M 行
- **THEN** `extend` 只读取行号 `>= N` 的内容
- **AND** 不调用旧行的 `read_prefix`/`read_line`

#### Scenario: 部分块继续填充

- **WHEN** 旧总行数不是块大小（1024）整数倍
- **THEN** 最后一个部分块 MUST 继续聚合新增行
- **AND** 块数仍为 `ceil(total_lines / block_size)`

#### Scenario: 结果一致

- **WHEN** 对扩展后的索引执行任意 start/end 查询
- **THEN** 结果 MUST 与全量 `build` 后查询逐行一致
- **AND** `include_missing` 语义保持一致

#### Scenario: 乱序追加

- **WHEN** 新增行的时间戳小于旧索引最后时间键
- **THEN** `sorted` MUST 变为 false

### Requirement: 扩展失败不破坏原索引

`extend` 被取消或失败时 SHALL 返回 False，且 MUST NOT 修改原索引的块、`total_lines`、`sorted` 或 `last_key`；调用方可以重试或回退全量重建。

#### Scenario: 取消后重试

- **WHEN** `extend` 中途取消
- **THEN** 原索引仍可服务旧范围查询
- **AND** 再次 `extend` 不会重复累计已读行

### Requirement: 追加时保留有效时间索引

`FileBridge` SHALL 在纯尾部 append（未触及最后一行）时保留 `time_index_cache`；replace/rewrite/truncate 或 `touched_last_line` MUST 清空缓存。

#### Scenario: 纯追加保留

- **WHEN** watch 检测到 append 且 `touched_last_line` 为 false
- **THEN** 会话时间索引缓存 MUST 保留
- **AND** 下一次全量分析时索引扩展而非重建

#### Scenario: 非纯追加清空

- **WHEN** change 为 replace/rewrite/truncate 或追加补完了旧最后一行
- **THEN** 缓存 MUST 清空
- **AND** 后续查询重新构建索引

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
