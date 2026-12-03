# large-file-live-watch Specification

## Purpose

让大文件实时监视在追加时只处理新增内容，并通过增量统计、流式扫描与任务合并保持 CPU 与内存使用有界。

## Requirements

### Requirement: 追加快路径

系统 SHALL 在文件仅追加且分析配置未变化时，只分析 `[旧 EOF, 新 EOF)` 的新增行，并把结果合并进已有可见行/搜索匹配；截断、替换、重写或分析配置变化时 SHALL 回退全量分析。

#### Scenario: 追加后只分析新行

- **WHEN** 已监视文件追加两行
- **THEN** 可见行与搜索匹配只计算新增两行并合并，不重新扫描文件头

#### Scenario: 追加内容被过滤

- **WHEN** 已启用过滤/搜索，追加行中只有部分命中
- **THEN** 合并后的可见行、匹配计数与导航结果与全量分析一致

#### Scenario: 非追加变化回退

- **WHEN** 文件被截断或替换
- **THEN** 走全量分析路径并发布新的 revision

### Requirement: 级别统计增量更新

系统 SHALL 在追加时基于上一次已发布统计增量合并新增行的级别计数；全量统计输出 SHALL 流式解析，不缓存全部匹配行。

#### Scenario: 追加不触发全量 stats

- **WHEN** 已有级别统计缓存且文件仅追加
- **THEN** 新统计来自旧计数加新增行计数，不调用全量 rg 统计

#### Scenario: 多级别行按优先级计数

- **WHEN** 新增行同时包含 WARN 与 ERROR
- **THEN** 只计入 ERROR，与全量统计口径一致

### Requirement: 扫描合并与背压

系统 SHALL 在刷新进行中合并后续追加/配置变更，只发布最新已提交版本，避免同一文件多个全量扫描并发。

#### Scenario: 刷新中再次追加

- **WHEN** 一次 watch 刷新尚未完成时文件再次追加
- **THEN** 不启动并行的第二套全量扫描，完成后按最新 revision 再刷新
