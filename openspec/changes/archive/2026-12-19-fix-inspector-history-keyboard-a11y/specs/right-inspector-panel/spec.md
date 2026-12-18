# Spec Delta

## ADDED Requirements

### Requirement: 检视台折叠标题与书签条目键盘可操作

右侧检视台的“图层 / 书签”折叠标题 SHALL 具备按钮角色、键盘焦点、`aria-expanded` 状态并支持 Enter/Space 折叠展开；折叠标题组件身份 MUST 在状态更新间保持稳定，切换后焦点不得因 DOM 重挂载而丢失。书签条目 SHALL 具备按钮角色与键盘焦点，支持 Enter/Space 跳转；删除按钮 SHALL 声明 `type="button"` 与“删除书签”可访问名称，且其操作不得触发条目跳转。

#### Scenario: 折叠标题键盘切换并保留焦点

- **WHEN** 焦点位于“图层”折叠标题且用户按下 Enter 或 Space
- **THEN** 图层区折叠/展开且 `aria-expanded` 同步更新
- **AND** 标题 DOM 元素保持同一节点且焦点仍在标题上
- **AND** “书签”标题同样支持键盘切换

#### Scenario: 书签条目键盘跳转与删除隔离

- **WHEN** 焦点位于书签条目且用户按下 Enter 或 Space
- **THEN** 调用 `onJumpToBookmark(lineIndex)`
- **AND** 删除按钮为 `type="button"`、名称为“删除书签”，点击/键盘仅调用 `onToggleBookmark` 而不触发跳转
