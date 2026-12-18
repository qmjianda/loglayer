# bookmark-state-isolation Specification

## Purpose
TBD - created by archiving change fix-bookmarks-stale-file-state. Update Purpose after archive.

## Requirements

### Requirement: 文件切换时书签状态隔离

切换到无书签缓存的文件时，`useBookmarks` SHALL 立即清空上一文件的 `bookmarks` 与 `previews` 状态，待新文件请求返回后再写入；命中缓存时 SHALL 立即展示该文件缓存值。旧文件的迟到响应 MUST 被丢弃。

#### Scenario: 切换到未缓存文件

- **WHEN** 文件 A 已加载书签 `{1: ''}`，用户切换到未缓存的文件 B 且 B 的请求尚未返回
- **THEN** `bookmarks` 与 `previews` 立即为空对象
- **AND** B 响应返回后显示 B 的书签

#### Scenario: 切换到已缓存文件

- **WHEN** 目标文件 B 已有缓存书签
- **THEN** 立即显示 B 的缓存书签并后台刷新，不显示 A 的数据
