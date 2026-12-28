## ADDED Requirements

### Requirement: 文件关闭时清理模块级书签缓存

文件通过标签移除（`handleFileRemove`）或面板关闭（`handleFileClosed`）关闭时，系统 SHALL 使 `useBookmarks` 模块级 per-file 缓存中该文件的条目失效，使缓存规模受当前打开文件数约束。关闭后以同一 fileId 重新打开时，MUST NOT 同步展示关闭前的陈旧缓存书签/预览/锚点，SHALL 清空旧状态并向宿主重新拉取。

#### Scenario: 关闭文件清理缓存并重新拉取

- **WHEN** 文件 A 的书签已加载并写入模块缓存，用户关闭文件 A（标签移除或面板关闭）
- **THEN** A 的书签缓存条目被删除
- **AND** 之后重新打开 A 时请求返回前书签为空，宿主返回后展示最新书签

#### Scenario: 两种关闭路径均清理

- **WHEN** 调用 `handleFileRemove` 或 `handleFileClosed` 关闭文件
- **THEN** 对应 fileId 的模块级书签缓存均被失效
