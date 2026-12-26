# Spec Delta

## ADDED Requirements

### Requirement: 最大时间戳缓存复用与增量延续

`SourceFile` MUST 按源版本缓存全文件最大可解析时间戳；同一版本内重复查询与重复构造 `anchor=latest` 相对时间条件 MUST 复用缓存而不再全量逐行解码解析。增量追加新版本时，若旧版本已建立缓存，MUST 以旧最大值为种子仅扫描新增后缀行（`touched_last_line` 时从旧末行开始）更新缓存；编码切换与 cutoff 视图 MUST 重新按新内容/前缀计算。`anchor=latest` 的计划 MUST 在同一源版本内允许计划缓存命中；`anchor=now`/缺省 MUST 不进入计划缓存。

#### Scenario: 同版本重复视图命中计划缓存

- **WHEN** 对同一已打开文件连续两次应用相同的 `RELATIVE_TIME_FILTER anchor=latest` 视图
- **THEN** 第二次直接复用计划缓存（诊断 `pipeline.computed` 不增加、`memory_hit` 增加 1）
- **AND** 过滤结果按最新时间戳 cutoff 正确（旧行隐藏、最新行可见）

#### Scenario: 增量追加延续最大时间戳缓存

- **WHEN** 已缓存最大时间戳 11:00 的文件追加/补全末行写入 12:30，再追加更早的 08:00 行
- **THEN** 新版本最大时间戳分别更新为 12:30 并保持 12:30
- **AND** 不丢失旧前缀中的最大值

#### Scenario: cutoff 与编码切换重新计算

- **WHEN** 对同一文件创建只包含首行的 cutoff 视图或切换编码后重新索引
- **THEN** 最大时间戳只基于该视图/新编码内容计算（不错误复用完整文件旧缓存）

#### Scenario: anchor=now 不被计划缓存

- **WHEN** 相对时间过滤缺省或 `anchor=now`
- **THEN** `layers_allow_cache` 返回 false，不缓存随时间变化的 cutoff 结果
- **AND** `anchor=latest` 返回 true
