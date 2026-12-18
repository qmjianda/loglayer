# async-navigation-isolation Specification

## Purpose
TBD - created by archiving change fix-async-nav-stale-file. Update Purpose after archive.

## Requirements

### Requirement: 异步书签导航响应按文件隔离

F2/Shift+F2 书签导航与书签跳转在等待后端索引换算期间，若用户切换文件或组件卸载，SHALL 丢弃迟到的旧响应，MUST NOT 将旧文件行索引应用到新文件的滚动/高亮状态或调用跳转回调；同文件正常导航行为保持不变，索引非法仍忽略。

#### Scenario: F2 等待期间切换文件

- **WHEN** 在文件 A 按 F2 发起最近书签查询，响应返回前切换到文件 B
- **THEN** A 的迟到响应不调用 `setScrollToIndex` / `setHighlightedIndex`

#### Scenario: 书签跳转等待期间切换文件

- **WHEN** 在文件 A 点击书签跳转，`physicalToVisualIndex` 返回前切换到文件 B
- **THEN** 迟到的视觉索引不触发 `onJump`

#### Scenario: 同文件正常导航

- **WHEN** 未切换文件且查询返回合法索引
- **THEN** 正常滚动/高亮到目标行（无书签索引时保持不变）
