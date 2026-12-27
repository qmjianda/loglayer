# find-widget-per-panel Specification

## Purpose
TBD - created by syncing change per-tab-find-widget. Update Purpose after archive.

## Requirements

### Requirement: 每面板独立渲染 find widget 实例

系统 SHALL 在每个 dockview 面板（tab）内独立渲染一个 find widget 实例，定位在该面板右上角；各实例读写各自面板的搜索状态（词/配置/可见性/当前匹配），互不干扰。

#### Scenario: 分屏时各面板各有 widget

- **WHEN** 用户将两个面板分屏显示且两个面板都展开了 find widget
- **THEN** 每个面板在自身右上角显示各自的 find widget

#### Scenario: 各面板 widget 状态独立

- **WHEN** 面板 A 的 find widget 搜索 "error"，面板 B 的 find widget 搜索 "timeout"
- **THEN** 两个 widget 各自显示自己的搜索词与匹配计数，互不影响

#### Scenario: 面板关闭后 widget 与状态销毁

- **WHEN** 用户关闭一个面板
- **THEN** 该面板的 find widget 随面板卸载，其搜索状态被释放

### Requirement: 非激活面板的 widget 可见但非交互

系统 SHALL 在面板非激活时仍显示该面板已展开的 find widget，但使其不可交互（输入不可编辑、按钮不可点击、不获取焦点），点击该区域可激活面板并恢复交互。

#### Scenario: 非激活面板 widget 保持可见

- **WHEN** 面板 A 展开 find widget 后用户激活面板 B
- **THEN** 面板 A 的 find widget 仍可见，并显示面板 A 自己的搜索词与计数

#### Scenario: 非激活面板 widget 不可交互

- **WHEN** 面板 A 处于非激活状态且其 find widget 可见
- **THEN** 面板 A 的 find widget 输入框与按钮均不可交互

#### Scenario: 点击非激活面板的 widget 激活该面板

- **WHEN** 用户点击非激活面板 A 可见的 find widget 区域
- **THEN** 面板 A 被激活，其 find widget 恢复可交互

### Requirement: Ctrl+F 打开/聚焦 find widget

系统 SHALL 在按下 Ctrl+F 时对**激活面板**执行：widget 未展开则展开并聚焦输入框；已展开则聚焦输入框并全选已有搜索词。

#### Scenario: Ctrl+F 打开 widget 并聚焦

- **WHEN** 激活面板的 find widget 未展开时用户按 Ctrl+F
- **THEN** 该面板的 find widget 展开且输入框获得焦点

#### Scenario: Ctrl+F 重复按下全选已有词

- **WHEN** 激活面板的 find widget 已展开且输入框已有搜索词时用户再次按 Ctrl+F
- **THEN** 输入框获得焦点且全部文字被选中

#### Scenario: 无激活面板时 Ctrl+F 不生效

- **WHEN** 当前没有激活面板时用户按 Ctrl+F
- **THEN** 不展开任何 find widget，无副作用

### Requirement: find widget 结构与交互对齐 VSCode

系统 SHALL 使 find widget 的布局结构、尺寸与交互对齐 VSCode：元素顺序为输入框（内嵌大小写/全字/正则切换）、匹配计数、上一/下一匹配按钮、关闭按钮；无匹配时计数显示"无结果"且呈错误态配色；Esc 第一段收起 widget 保留搜索词与高亮。

#### Scenario: 元素顺序对齐 VSCode

- **WHEN** find widget 展开
- **THEN** 从左到右依次为：输入框（含 Aa/全字/正则切换按钮）、匹配计数（如 "1/10"）、上一个、下一个、关闭按钮

#### Scenario: 无匹配提示

- **WHEN** 搜索词在当前面板文件中无任何匹配
- **THEN** widget 的计数区域显示"无结果"并以错误态颜色显示

#### Scenario: 输入框聚焦态样式

- **WHEN** find widget 的输入框获得焦点
- **THEN** 输入框显示聚焦边框（项目主题聚焦色）

### Requirement: find widget 使用项目主题配色

系统 SHALL 使用项目统一主题 token（`index.css` 的 `--bg-*`/`--fg-*`/`--border-*`/`--input-bg`/`--color-*` 体系）渲染 find widget，随 dark/light 主题自动切换，不引入 VSCode 主题色值。

#### Scenario: 暗色主题配色

- **WHEN** 应用为暗色主题时展开 find widget
- **THEN** widget 背景/边框/文本/输入框使用暗色主题的对应 token

#### Scenario: 亮色主题配色

- **WHEN** 应用为亮色主题时展开 find widget
- **THEN** widget 背景/边框/文本/输入框使用亮色主题的对应 token，保持可读对比度

### Requirement: find widget 支持拖拽调宽

系统 SHALL 支持通过 widget 左缘拖拽调整宽度，最小宽度为初始宽度；双击拖拽把手时最大化至面板可用宽度。

#### Scenario: 拖拽调整宽度

- **WHEN** 用户拖动 find widget 左缘把手
- **THEN** widget 宽度随拖动变化，且不小于初始宽度

#### Scenario: 双击最大化

- **WHEN** 用户双击 find widget 左缘把手
- **THEN** widget 宽度最大化至当前面板可用宽度

### Requirement: 保留高亮/过滤模式切换
系统 SHALL 在 find widget 中保留"高亮/过滤"模式切换按钮（VSCode 无此功能），以紧凑样式置于输入框左侧，用于切换仅高亮与过滤（隐藏不匹配行）两种搜索模式。切换为过滤模式后，日志视图 SHALL 仅显示当前面板搜索匹配的行；切回高亮模式或清空搜索词后 SHALL 恢复图层过滤后的完整视图。

#### Scenario: 切换搜索模式
- **WHEN** 用户点击 find widget 的高亮/过滤切换按钮
- **THEN** 搜索模式在"仅高亮"与"过滤"之间切换，按钮显示当前模式

#### Scenario: 过滤模式隐藏不匹配行
- **WHEN** 用户处于过滤模式且当前搜索有匹配
- **THEN** 日志视图只显示匹配行，不匹配行不可见
- **AND** 匹配计数、当前匹配位置与可见行集合一致

#### Scenario: 清空搜索恢复完整视图
- **WHEN** 用户处于过滤模式并清空搜索词
- **THEN** 日志视图恢复为图层过滤后的完整可见行集合

#### Scenario: 切回高亮模式恢复完整视图
- **WHEN** 用户从过滤模式切回高亮模式
- **THEN** 日志视图恢复为图层过滤后的完整可见行集合
- **AND** 匹配文本保持高亮

#### Scenario: 过滤模式与图层过滤叠加
- **WHEN** 用户已启用 FILTER 图层，并开启过滤模式搜索
- **THEN** 日志视图只显示同时满足图层过滤条件与搜索匹配的行

#### Scenario: 各面板过滤模式独立
- **WHEN** 面板 A 处于过滤模式、面板 B 处于高亮模式
- **THEN** 面板 A 隐藏不匹配行，面板 B 显示图层过滤后的完整视图
- **AND** 两个面板的搜索配置互不影响

### Requirement: 面板身份单一来源

系统 SHALL 以 dockview panel id 作为面板身份的唯一来源，per-tab 搜索状态（词/配置/可见性/焦点请求）SHALL 按该身份读写；面板参数中 SHALL NOT 存在需要与 panel id 保持同步的冗余身份副本。

#### Scenario: 任意面板 Ctrl+F 均可用

- **WHEN** 用户点击任一日志面板（无论面板来自新建打开还是布局恢复）并按下 Ctrl+F
- **THEN** 该面板的 find widget 打开且输入框获得焦点

#### Scenario: 分屏下逐面板独立验证

- **WHEN** 两个面板垂直分屏，用户分别在两个面板上按 Ctrl+F
- **THEN** 每次都是当前激活面板的 find widget 打开并获得焦点，另一面板不受影响

### Requirement: Ctrl+F 始终打开并聚焦 find widget

系统 SHALL 保证用户按下 Ctrl+F（macOS 为 Cmd+F）后，激活面板的 find widget 打开且输入框获得焦点并全选已有搜索词；仅当界面上没有任何日志面板时才允许 no-op。

#### Scenario: 激活面板存在时打开并聚焦

- **WHEN** 用户已点击某个日志面板，按下 Ctrl+F
- **THEN** 该面板 find widget 打开
- **AND** 其输入框获得焦点并全选已有词（若有）

### Requirement: 重复 Ctrl+F 幂等聚焦

find widget 已打开时再次按下 Ctrl+F SHALL 使输入框重新获得焦点并全选已有词，SHALL NOT 关闭或重建 widget。

#### Scenario: 已打开时重复按键

- **WHEN** find widget 处于展开状态，用户再次按下 Ctrl+F
- **THEN** 输入框获得焦点且内容被全选
- **AND** widget 保持展开、无闪烁重建

#### Scenario: 焦点在其他输入框时按键不被吞

- **WHEN** 焦点位于其他输入控件（如图层配置表单），用户按下 Ctrl+F
- **THEN** find widget 仍按上述语义打开/聚焦（全局快捷键优先级不受 isInput 守卫影响的行为保持明确）

### Requirement: 搜索过滤模式匹配集与可见集收敛一致

当搜索处于过滤模式且查询非空时，`PlanResult.matches` MUST 等于 `base_visible ∩ raw_matches`（与 `visible` 为同一集合），被 FILTER/LEVEL/JSON_FIELD/TIME 等基础过滤隐藏的搜索命中 MUST NOT 计入匹配计数、rank 导航或结果分页。高亮模式 MUST 保持全文件原始匹配集且 `visible` 为基础过滤集。增量追加后的过滤模式匹配集 MUST 与全量重算一致。

#### Scenario: 过滤模式下图层隐藏全部命中

- **WHEN** FILTER 图层保留 `ERROR` 行，搜索 `INFO` 且模式为过滤
- **THEN** 可见集为空且 `matches` 为空
- **AND** 匹配计数为 0

#### Scenario: 过滤模式保留交集命中

- **WHEN** FILTER 图层保留 `ERROR` 行，搜索 `alpha`（仅命中 `ERROR alpha`）且模式为过滤
- **THEN** 可见集与 `matches` 均为 `[0]`

#### Scenario: 高亮模式不收敛匹配集

- **WHEN** 同样 FILTER(`ERROR`) 图层下搜索 `INFO` 但模式为高亮
- **THEN** 可见集为 `ERROR` 行 `[0,2,4]`
- **AND** `matches` 仍为全文件原始命中 `[1,3,5]`
