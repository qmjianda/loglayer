# layer-widgets Specification

## Purpose
让图层列表、图层配置表单与取色器在明暗主题下保持一致，并提供符合常见编辑器习惯的键盘与无障碍交互。

## Requirements

### Requirement: 图层组件使用主题变量

系统 SHALL 使图层面板、动态表单和取色器的背景、文字、边框、悬停与选中态使用统一主题变量，在深色和浅色主题下保持可读对比度。

#### Scenario: 浅色主题图层列表

- **WHEN** 用户在浅色主题下打开右侧图层面板
- **THEN** 图层行、工具栏、计数徽标和重命名输入框使用浅色主题背景与前景
- **AND** 选中行和悬停行有清晰但不过度刺眼的状态反馈

#### Scenario: 浅色主题配置表单

- **WHEN** 用户在图层面板选中一个高亮图层
- **THEN** 配置表单的输入框、下拉框、复选开关和颜色选择器使用浅色主题
- **AND** 不再出现深色输入框叠加浅色文字的不可读区域

### Requirement: 图层行键盘可操作

系统 SHALL 让每个图层行可聚焦，并支持 Enter/Space 选中、F2 重命名；行内操作按钮 SHALL 提供可访问名称与可见焦点。

#### Scenario: 键盘选中图层

- **WHEN** 焦点位于图层行且用户按下 Enter 或 Space
- **THEN** 该图层被选中，右侧属性区显示其配置
- **WHEN** 再次按下 Enter 或 Space
- **THEN** 取消选中并恢复文件摘要

#### Scenario: 键盘重命名

- **WHEN** 焦点位于图层行且用户按下 F2
- **THEN** 图层名称进入编辑态
- **AND** Enter 提交、Escape 取消

#### Scenario: 行内按钮焦点

- **WHEN** 用户用 Tab 聚焦重命名、启用/禁用或删除按钮
- **THEN** 按钮显示清晰焦点环
- **AND** 按钮具有“重命名”“禁用/启用”“删除”的可访问名称

### Requirement: 取色器可访问且有校验

系统 SHALL 使取色器的颜色预览成为可聚焦按钮，色板按钮提供 ARIA 选中状态，HEX 输入对非法值给出明确错误反馈。

#### Scenario: 选择推荐色

- **WHEN** 用户点击或键盘激活某个推荐色块
- **THEN** 该颜色被应用并标记为选中
- **AND** 色块按钮具有可访问名称和 `aria-pressed` 状态

#### Scenario: HEX 非法输入

- **WHEN** 用户在 HEX 输入框输入非 `#RRGGBB` 内容
- **THEN** 不应用颜色，并显示“请输入 #RRGGBB”错误提示
- **AND** 输入框设置 `aria-invalid="true"`
- **WHEN** 输入恢复合法值
- **THEN** 颜色立即应用，错误提示消失

#### Scenario: 颜色预览可键盘触发

- **WHEN** 用户用 Tab 聚焦颜色预览并按下 Enter 或 Space
- **THEN** 打开系统颜色选择器
