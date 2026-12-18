# Spec Delta

## ADDED Requirements

### Requirement: 侧栏分区与最近/历史文件项键盘可操作

左侧栏“资源管理器 / 最近文件 / 历史文件”分区标题 SHALL 具备按钮角色、键盘焦点与 `aria-expanded` 状态，并支持 Enter/Space 折叠与展开（清空按钮等嵌套交互不冒泡触发折叠）。最近文件与历史文件条目 SHALL 具备按钮角色与键盘焦点，支持 Enter/Space 打开/激活；嵌套移除按钮 SHALL 声明 `type="button"` 与显式可访问名称，且其键盘/点击不得触发父条目打开。“浏览并打开”按钮文案 SHALL 为纯中文并声明 `type="button"`。

#### Scenario: 分区标题键盘折叠

- **WHEN** 焦点位于“资源管理器”分区标题且用户按下 Enter 或 Space
- **THEN** 分区折叠/展开切换且 `aria-expanded` 同步更新
- **AND** 最近文件/历史文件分区标题同样支持键盘切换

#### Scenario: 最近/历史文件键盘打开

- **WHEN** 焦点位于最近文件或历史文件条目且用户按下 Enter 或 Space
- **THEN** 分别调用 `onOpenRecent` 或 `onFileActivate`
- **AND** 嵌套移除按钮执行移除操作且不触发打开

#### Scenario: 侧栏按钮文案与语义

- **WHEN** 渲染“浏览并打开”按钮
- **THEN** 可访问名称精确为“浏览并打开”，不包含英文 `(Open)` 后缀
- **AND** 按钮声明 `type="button"`
