# form-accessible-names Specification

## Purpose

搜索/查找/快捷键搜索/工作区搜索/图层重命名/设置数字输入/预设名称输入具备显式 `aria-label`，SearchInput 的大小写、全字、正则开关具有可访问名称；placeholder/title/交互保持不变。

## Requirements

### Requirement: 表单输入具备显式可访问名称

搜索/查找/快捷键搜索/工作区搜索/图层重命名/设置数字输入/预设名称输入 SHALL 具有显式 `aria-label`，可由 role 与 name 定位；SearchInput 的大小写、全字、正则开关 MUST 具有可访问名称。现有 placeholder、title 与交互 MUST 保持不变。

#### Scenario: 查找条

- **WHEN** 查找条渲染
- **THEN** 文本输入可通过名称“查找”定位

#### Scenario: 搜索输入

- **WHEN** SearchInput 使用 placeholder “搜索...”
- **THEN** 输入可访问名称为“搜索...”，三个开关可按名称定位

#### Scenario: 设置数字输入

- **WHEN** 设置面板渲染“字体大小”
- **THEN** 数字输入可通过名称“字体大小”定位

#### Scenario: 预设名称

- **WHEN** 保存预设浮层打开
- **THEN** 名称输入可通过名称“预设名称”定位

### Requirement: 搜索选项开关与图标按钮暴露按钮语义和状态

搜索/查找组件的选项开关（区分大小写、全字匹配、正则表达式）SHALL 设置 `type="button"`、显式 `aria-label` 与反映当前布尔配置的 `aria-pressed`。`EditorFindWidget` 的搜索模式按钮 SHALL 暴露 `aria-pressed`（过滤模式为 true）并保留可见文字“高亮/过滤”作为可访问名称，导航/关闭按钮 SHALL 具有可访问名称与 `type="button"`。`SearchPanel` 的清除/历史/导航图标按钮 SHALL 具有可访问名称与 `type="button"`，历史删除图标按钮 SHALL 具有“删除该搜索历史”可访问名称。装饰性图标 SVG SHALL 标记 `aria-hidden`。

#### Scenario: SearchInput 开关暴露状态并保持切换

- **WHEN** `SearchInput` 以 `config={ regex: true, caseSensitive: false, wholeWord: true }` 渲染
- **THEN** 三个开关按钮均有 `type="button"` 与对应 `aria-pressed`（false/true/true）
- **AND** 点击“区分大小写”仍以 `{ ...config, caseSensitive: true }` 调用 `onConfigChange`

#### Scenario: SearchPanel 开关与历史删除按钮可访问

- **WHEN** `SearchPanel` 渲染且配置为 regex=true、caseSensitive=false、wholeWord=true
- **THEN** 三个开关可按名称“区分大小写 / 全字匹配 / 使用正则表达式”定位，具有 `type="button"` 与对应 `aria-pressed`
- **AND** 搜索历史展开后存在名称为“删除该搜索历史”的 `type="button"` 按钮

#### Scenario: EditorFindWidget 模式与导航按钮语义

- **WHEN** `EditorFindWidget` 以 searchMode="filter" 渲染
- **THEN** 模式按钮可访问名称为“过滤”、`aria-pressed="true"` 且 `type="button"`
- **AND** searchMode="highlight" 时名称变为“高亮”且 `aria-pressed="false"`
- **AND** 上一个匹配项/下一个匹配项/关闭查找按钮均可按名称定位且 `type="button"`
