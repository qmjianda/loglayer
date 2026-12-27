# shortcut-discovery Specification

## Purpose
让用户无需记忆或查阅外部文档，就能发现、搜索并正确使用应用的键盘快捷键与命令。

## Requirements

### Requirement: 快捷键定义集中且平台化展示

系统 SHALL 以单一注册表定义快捷键的分类、描述与键位，并按平台显示：macOS 显示 `⌘` 等符号，其他平台显示 `Ctrl`。快捷键面板、命令面板和帮助页展示的键位 SHALL 与该注册表一致，不得出现未实现或已失效的快捷键。

#### Scenario: macOS 显示 Command

- **WHEN** 应用运行在 macOS 且用户打开快捷键面板
- **THEN** 组合键显示为 `⌘ + …` 形式
- **AND** 不显示 `Ctrl`

#### Scenario: 非 macOS 显示 Ctrl

- **WHEN** 应用运行在 Windows 或 Linux 且用户打开快捷键面板
- **THEN** 组合键显示为 `Ctrl + …` 形式

#### Scenario: 展示已实现快捷键

- **WHEN** 快捷键面板打开
- **THEN** 面板只列出当前实际注册并可用的快捷键
- **AND** 包含分屏、关闭面板、跳转、搜索、复制、缩放与诊断等操作

### Requirement: 快捷键面板支持搜索

系统 SHALL 允许在快捷键面板中按操作描述、分类或键位过滤快捷键，并在无结果时显示明确提示。

#### Scenario: 搜索过滤

- **WHEN** 用户在快捷键面板搜索框输入“分屏”
- **THEN** 面板只显示与分屏相关的快捷键及其分类
- **AND** 清空搜索后恢复完整列表

#### Scenario: 无匹配结果

- **WHEN** 用户输入不存在的关键词
- **THEN** 面板显示“没有匹配的快捷键”而不是空白区域

### Requirement: 快捷键与命令面板入口

系统 SHALL 支持 `?` 打开快捷键面板、`F1` 和 `Ctrl/Cmd + Shift + P` 打开命令面板；输入框聚焦时不处理这些单键入口。

#### Scenario: 问号打开快捷键面板

- **WHEN** 焦点不在输入控件内且用户按下 `?`
- **THEN** 快捷键面板打开
- **WHEN** 焦点在搜索输入框内且用户输入 `?`
- **THEN** 输入框正常输入问号，不打开快捷键面板

#### Scenario: F1 打开命令面板

- **WHEN** 焦点不在输入控件内且用户按下 `F1`
- **THEN** 命令面板打开并聚焦搜索框

### Requirement: 命令面板可发现完整操作

系统 SHALL 在命令面板中提供文件、面板、视图、搜索、图层、书签、复制、缩放、设置与帮助命令，显示平台化快捷键提示，并对无匹配结果给出中文提示。

#### Scenario: 搜索命令

- **WHEN** 用户在命令面板输入“分屏”
- **THEN** 列表显示“向右分屏”“向下分屏”及对应快捷键
- **AND** 选择后执行对应操作并关闭命令面板

#### Scenario: 无匹配命令

- **WHEN** 用户输入不存在的命令关键词
- **THEN** 命令面板显示“没有找到匹配的命令”

#### Scenario: 复制路径命令

- **WHEN** 当前存在激活文件且用户执行“复制文件路径”
- **THEN** 文件绝对路径被写入剪贴板并显示成功提示
- **WHEN** 没有激活文件
- **THEN** 该命令禁用或提示无可用文件

### Requirement: 输入框内全局命令快捷键

系统 SHALL 允许 `Ctrl/Cmd+Shift+P` 与 `F1` 在输入框聚焦时打开命令面板；普通字符和 `?` 仍按输入处理。

#### Scenario: 搜索框内打开命令面板

- **WHEN** 搜索输入框聚焦且用户按下 `Ctrl/Cmd+Shift+P`
- **THEN** 命令面板打开

#### Scenario: 输入问号

- **WHEN** 输入框聚焦且用户输入 `?`
- **THEN** 输入框正常输入问号，不打开快捷键面板

### Requirement: 全局 F2 书签导航让位输入态与已消费事件

全局 F2/Shift+F2 书签导航监听 SHALL 在事件目标为 input/textarea/select/contentEditable 控件时让位（不触发导航、不 `preventDefault`）；事件已被其他处理器 `preventDefault` 时 MUST 跳过，避免与图层行 F2 重命名等操作冲突。非输入区域正常触发下一个/上一个书签导航。

#### Scenario: 输入控件内按 F2

- **WHEN** 焦点位于 input、textarea、select 或 contentEditable 元素内并按下 F2
- **THEN** 不调用书签导航接口
- **AND** 事件不被全局处理器 `preventDefault`

#### Scenario: 图层行重命名消费 F2

- **WHEN** 图层行处理器响应 F2 重命名并调用 `preventDefault`
- **THEN** window 级书签导航监听跳过该事件

#### Scenario: 普通区域 F2 导航

- **WHEN** 焦点不在可编辑控件且按 F2 / Shift+F2
- **THEN** 分别导航到下一个 / 上一个书签

### Requirement: 命令面板键盘选中项保持可见

命令面板在键盘上下导航或过滤结果变化后，SHALL 将当前选中命令按钮滚动到滚动容器可见区域内（`scrollIntoView({ block: 'nearest' })`），确保长列表中用户能持续看到当前高亮与 Enter 将执行的命令。

#### Scenario: 长列表方向键导航自动滚动

- **WHEN** 命令面板包含超出可视高度的命令列表，用户按 ArrowDown 选中下一条命令
- **THEN** 该选中按钮的 `aria-selected` 为 true
- **AND** 对该按钮调用 `scrollIntoView({ block: 'nearest' })`

#### Scenario: 过滤后选中项仍可见

- **WHEN** 用户输入关键词过滤命令，选中索引被校正到有效可用项
- **THEN** 新选中项滚动到可见区域
- **AND** 禁用项仍不会成为选中项或被执行

### Requirement: 全部折叠快捷键可发现且输入态让位

“全部折叠隐藏段”SHALL 注册到统一快捷键注册表并出现在快捷键面板与命令面板中，非 macOS 显示 `Ctrl + Alt + [`、macOS 显示 `⌘ + Option + [` 等平台化键位；实际监听 MUST 使用物理键 `BracketLeft` 识别以避免 Option/Alt 组合产生不同字符。焦点位于 input、textarea、select 或 contentEditable 控件时 MUST 不触发该快捷键，也不 `preventDefault`。

#### Scenario: 快捷键面板展示
- **WHEN** 用户打开快捷键面板并搜索“折叠”
- **THEN** 显示“全部折叠隐藏段”及平台化键位
- **AND** 触发后折叠当前文件的全部展开隐藏段

#### Scenario: 输入框内不触发
- **WHEN** 焦点在搜索输入框内按下 `Ctrl/Cmd+Alt+[`
- **THEN** 不调用全部折叠命令
- **AND** 事件不被快捷键处理器阻止
