# file-tree-navigation

## ADDED Requirements

### Requirement: 大目录离屏渲染

系统 SHALL 对文件树行使用浏览器离屏渲染提示（`content-visibility: auto`），减少展开大目录时的布局/绘制开销。

#### Scenario: 展开大目录

- **WHEN** 用户展开包含大量文件的目录
- **THEN** 屏幕外行不参与完整布局与绘制
- **AND** 键盘/鼠标交互保持正常
