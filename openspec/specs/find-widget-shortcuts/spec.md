# find-widget-shortcuts Specification

## Purpose
TBD - created by archiving change fix-find-widget-alt-shortcuts. Update Purpose after archive.

## Requirements

### Requirement: 查找框 Alt 快捷键切换搜索选项

编辑器查找条与侧栏搜索框聚焦时，按 `Alt+C` / `Alt+W` / `Alt+R` SHALL 分别切换区分大小写 / 全字匹配 / 正则表达式选项，并 `preventDefault` 阻止字符输入或浏览器默认行为；macOS Option 改变 `event.key` 时 MUST 通过物理键 `code`（KeyC/KeyW/KeyR）识别。

#### Scenario: 编辑器查找条切换选项

- **WHEN** 焦点在 `EditorFindWidget` 查找输入框并按下 Alt+C（或 macOS 产生 `ç` + `code=KeyC`）
- **THEN** `onConfigChange` 切换 `caseSensitive` 且事件默认行为被阻止
- **AND** Alt+W / Alt+R 分别切换 `wholeWord` / `regex`

#### Scenario: 侧栏搜索框阻止默认输入

- **WHEN** 焦点在 `SearchPanel` 输入框并按下 Alt+C / Alt+W / Alt+R
- **THEN** 对应配置切换且事件 `defaultPrevented` 为 true

#### Scenario: 其他 Alt 组合不拦截

- **WHEN** 按下未定义的 Alt+X 等组合
- **THEN** 不切换搜索选项，不阻止默认行为
