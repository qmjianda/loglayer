# line-content-view Specification

## Purpose
TBD - created by archiving change line-content-view. Update Purpose after archive.

## Requirements

### Requirement: 统一的行内容读取语义

系统 SHALL 通过统一的 `LineContentView` 读取物理行与可见行：物理 offset → 有界解码 → LOGIC/Transform → 可选渲染缓存。渲染、搜索分页、书签预览与导出 MUST 共享该读取器；调用方只允许配置字节上限、是否保留截断标记与是否写入渲染缓存。

#### Scenario: Transform 在所有读取路径一致

- **WHEN** 会话启用 LOGIC/Transform 图层
- **THEN** `read_processed_lines`、`get_search_results_page`（可见与隐藏匹配）、`get_lines_by_indices`、导出返回同一变换后的内容
- **AND** 不再存在“渲染已屏蔽、导出仍是原文”的分叉

#### Scenario: CRLF 与截断边界

- **WHEN** 行包含 CRLF，或长度超过调用方字节上限
- **THEN** 返回内容不含 `\r`/`\n`
- **AND** 渲染与导出在 10000 字节处截断并追加 `... [truncated]`
- **AND** 书签预览最多读取 200 字节且不追加截断标记

#### Scenario: 可见行缓存

- **WHEN** 同一视觉索引在渲染路径被重复读取
- **THEN** 第二次命中 `session.rendering_cache`
- **AND** 不重复执行 decode 与 Transform

#### Scenario: 越界行保持 null 占位

- **WHEN** 渲染路径请求的区间包含越界或不可读位置
- **THEN** 返回数组长度不变
- **AND** 对应位置为 `null`，后续位置不压缩
