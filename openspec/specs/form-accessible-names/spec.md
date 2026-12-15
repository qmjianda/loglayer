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
