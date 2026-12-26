# Spec Delta

## ADDED Requirements

### Requirement: 书签锚点重定位后操作按解析行命中同一存储书签

当书签锚点因文件头插入等编辑重定位到新物理行时，`GetBookmarks` 返回的 `line_index` 为解析后行号；对同一 `file_id` 调用 `UpdateBookmarkComment`/`ToggleBookmark` MUST 通过锚点解析映射到原存储键，更新其注释或删除该条书签，不得新增重复书签或静默丢失更新；最近书签导航 MUST 按解析后的物理行排序选择目标行。

#### Scenario: 重定位后更新注释与移除

- **WHEN** 文件 `alpha/needle line/omega` 第 1 行添加书签后，在文件头插入 `header` 行并刷新监视，书签返回 `lineIndex=2`
- **THEN** 对 `lineIndex=2` 调用 `UpdateBookmarkComment("note")` 返回仍为 1 条书签且 comment 为 `note`
- **AND** 对 `lineIndex=2` 调用 `ToggleBookmark` 后书签集合为空（不产生第二条）
