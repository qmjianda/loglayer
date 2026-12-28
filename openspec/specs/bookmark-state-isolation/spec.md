# bookmark-state-isolation Specification

## Purpose
定义前端书签状态在文件切换、重新加载与关闭时的隔离与缓存生命周期语义，避免跨文件泄漏、陈旧缓存残留或无效状态污染。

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

### Requirement: 文件关闭时清理模块级书签缓存

文件通过标签移除（`handleFileRemove`）或面板关闭（`handleFileClosed`）关闭时，系统 SHALL 使 `useBookmarks` 模块级 per-file 缓存中该文件的条目失效，使缓存规模受当前打开文件数约束。关闭后以同一 fileId 重新打开时，MUST NOT 同步展示关闭前的陈旧缓存书签/预览/锚点，SHALL 清空旧状态并向宿主重新拉取。

#### Scenario: 关闭文件清理缓存并重新拉取

- **WHEN** 文件 A 的书签已加载并写入模块缓存，用户关闭文件 A（标签移除或面板关闭）
- **THEN** A 的书签缓存条目被删除
- **AND** 之后重新打开 A 时请求返回前书签为空，宿主返回后展示最新书签

#### Scenario: 两种关闭路径均清理

- **WHEN** 调用 `handleFileRemove` 或 `handleFileClosed` 关闭文件
- **THEN** 对应 fileId 的模块级书签缓存均被失效
