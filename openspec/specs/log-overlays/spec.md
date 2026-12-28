# log-overlays Specification

## Purpose
让日志区域的自研浮层与搜索结果面板在主题一致、键盘焦点、边界避让与大结果集分页场景下达到可日常使用的商用完成度。

## Requirements

### Requirement: 书签注释浮层在视口内且主题一致

系统 SHALL 在打开书签注释浮层时将其限制在视口内（保留边距），并在浅色/深色主题下使用对应主题变量。浮层 SHALL 具备对话框语义与可访问名称。

#### Scenario: 靠近右下角打开

- **WHEN** 用户在视口右下区域点击已有书签
- **THEN** 注释浮层向左/向上避让，完整可见且不产生页面滚动
- **AND** 浮层与视口边缘至少保留 8px 间距

#### Scenario: 浅色主题书签浮层

- **WHEN** 浅色主题下打开书签注释
- **THEN** 浮层背景、输入框、边框和文字使用浅色主题 token

#### Scenario: 键盘保存与关闭

- **WHEN** 注释输入框聚焦且用户按下 `Ctrl/Cmd + Enter`
- **THEN** 保存注释
- **WHEN** 用户按下 Escape
- **THEN** 关闭浮层且不保存

### Requirement: 跳转到行默认带入当前行

系统 SHALL 在打开跳转到行控件时预填当前高亮行并全选文本（没有当前行时留空），提供范围校验和可访问错误提示。

#### Scenario: 打开时预填当前行

- **WHEN** 当前高亮第 42 行且用户按下 `Ctrl/Cmd + G`
- **THEN** 输入框显示 `42` 且文本被全选

#### Scenario: 超出范围

- **WHEN** 用户输入大于总行数或小于 1 的行号
- **THEN** 控件显示范围错误并设置 `aria-invalid="true"`
- **AND** Enter 不执行跳转

#### Scenario: 主题一致

- **WHEN** 浅色主题下打开跳转控件
- **THEN** 输入框、边框、提示文字使用浅色主题并保持对比度

### Requirement: JSON 树可键盘展开并复制值

系统 SHALL 使 JSON 树节点可通过键盘展开/折叠，并为叶子值提供复制操作；语法颜色在明暗主题下均可读。

#### Scenario: 键盘展开折叠

- **WHEN** 焦点位于有子节点的 JSON 节点且用户按下 Enter 或 Space
- **THEN** 节点展开或折叠
- **AND** 节点暴露 `aria-expanded` 状态

#### Scenario: 复制叶子值

- **WHEN** 用户点击某个叶子值旁的复制按钮
- **THEN** 值文本写入剪贴板并显示“已复制”提示

#### Scenario: 非法 JSON

- **WHEN** 传入内容不是合法 JSON
- **THEN** 显示中文错误状态“JSON 格式无效”，而不是英文占位

### Requirement: 搜索结果虚拟化且按需分页

系统 SHALL 使用虚拟列表渲染搜索结果，只在滚动接近底部时加载下一页；初始打开不得连续拉取全部分页。结果行 SHALL 高亮搜索命中文本，并显示加载、错误和空状态。

#### Scenario: 初始只加载第一页

- **WHEN** 搜索有 500 个匹配且结果面板首次打开
- **THEN** 只请求第一页（最多 50 条）
- **AND** 不因状态更新自动请求后续页

#### Scenario: 滚动加载下一页

- **WHEN** 用户滚动到结果列表底部附近
- **THEN** 请求下一页并追加到列表
- **AND** 已加载计数更新为“已加载 / 总数”

#### Scenario: 高亮命中文本

- **WHEN** 结果行包含当前查询
- **THEN** 命中片段以高亮背景显示
- **AND** 区分大小写/正则/全字配置与搜索一致

#### Scenario: 加载失败

- **WHEN** 拉取匹配范围或行内容失败
- **THEN** 结果面板显示“加载搜索结果失败”及重试按钮
- **AND** 不清空已成功加载的结果

### Requirement: JSON 树嵌套节点键盘事件不冒泡影响祖先

JSON 树节点键盘处理器 MUST 仅响应当前聚焦节点自身触发的按键事件，MUST NOT 响应嵌套子节点冒泡的键盘事件；对嵌套节点按 Enter/Space 或方向键时，祖先节点的展开状态保持不变。

#### Scenario: 嵌套节点按 Enter 只折叠自身

- **WHEN** JSON 树展开 `outer.inner.leaf` 层级且焦点位于 `inner` 节点，用户按下 Enter 或 Space
- **THEN** 仅 `inner` 节点折叠
- **AND** 祖先 `outer` 节点保持展开且其子节点仍可见

#### Scenario: 叶子节点按方向键不影响祖先

- **WHEN** 焦点位于叶子节点，用户按下 ArrowLeft 或 ArrowRight
- **THEN** 所有祖先节点的展开/折叠状态保持不变

### Requirement: 日志右键菜单仅对已解析日志行提供行操作

日志视图右键菜单的行操作（切换书签、复制整行、复制整行（含行号））与“展开 JSON” MUST 仅针对 `displayRows` 中已解析且包含物理行号的日志行提供；行操作 MUST 使用物理行号，MUST NOT 以可视索引或 `undefined` 兜底。空白区域或尚未加载的骨架行在没有文本选区时 MUST NOT 打开空菜单或触发任何书签/复制/JSON 操作；存在选区时仅提供选区操作。“展开 JSON” MUST 依据该行内容是否合法 JSON 判定，不得仅因选中文本是 JSON 而展开非 JSON 行。

#### Scenario: 空白区域右键不写书签

- **WHEN** 用户在没有文本选区的日志视图空白区域右键
- **THEN** 不弹出仅含行操作的菜单，不调用切换书签/复制整行回调，不产生非法书签请求

#### Scenario: 骨架行尚未解析物理行时安全无操作

- **WHEN** 过滤视图下某骨架行尚未从宿主取得显示行数据，用户右键该行
- **THEN** 不将可视索引当作物理行号写入书签，不触发书签回调

#### Scenario: 过滤视图行操作使用物理行号

- **WHEN** 用户右键已加载日志行且该行物理行号为 3、可视索引为 0
- **THEN** “切换书签”以物理行号 3 回调，“复制整行（含行号）”使用物理行号 4 前缀

#### Scenario: 选区操作与 JSON 展开语义一致

- **WHEN** 用户在空白区域存在选区时右键，或选中 JSON 文本但当前行是普通日志行
- **THEN** 空白区域仅显示选区相关操作（复制选中/高亮/过滤）
- **AND** 当前行内容不是合法 JSON 时不显示“展开 JSON”

### Requirement: 自研弹出菜单焦点归还与键盘焦点循环

日志右键菜单与添加图层菜单等自研弹出菜单打开时 SHALL 将焦点移入首个可聚焦菜单项；菜单打开期间 `Tab`/`Shift+Tab` MUST 在菜单容器内全部可聚焦控件（含嵌套高亮色板等子菜单项）间循环，MUST NOT 将焦点逃逸到页面其他区域。菜单通过 Escape、选择菜单项或点击外部关闭后，焦点 SHALL 归还到打开前的触发元素；打开前无有效焦点（`body`/`html`/空）时，日志右键菜单 SHALL 退回聚焦日志视图容器。若菜单关闭由外部指针点击将焦点移到容器外其他可交互元素触发，系统 MUST NOT 抢回焦点。

#### Scenario: 右键菜单 Escape 关闭归还触发焦点

- **WHEN** 焦点位于可聚焦触发按钮时用户右键日志行打开右键菜单，随后按下 Escape
- **THEN** 菜单关闭且文档焦点回到该触发按钮
- **AND** 全局 Escape 监听不收到该事件

#### Scenario: 无预置焦点时关闭退还日志视图

- **WHEN** 文档当前无有效聚焦元素时用户右键日志行打开菜单，随后按下 Escape
- **THEN** 菜单关闭且焦点落在 `[data-logviewer]` 日志视图容器而非 `body`

#### Scenario: 菜单内 Tab 循环覆盖子菜单

- **WHEN** 右键菜单打开且焦点位于菜单项，用户按下 Tab 或 Shift+Tab
- **THEN** 焦点在当前菜单全部可聚焦控件间循环并保持在菜单容器内
- **AND** 已展开的高亮色板按钮同样进入 Tab 循环

#### Scenario: 添加图层菜单归还焦点且不抢外部焦点

- **WHEN** 用户从“添加图层”触发按钮打开菜单后按 Escape 关闭，或点击外部另一可交互控件关闭
- **THEN** Escape 关闭后焦点回到原触发按钮，Tab 在菜单内循环
- **AND** 外部点击关闭时若焦点已落在菜单外的新可交互控件上，不将焦点抢回原触发按钮

### Requirement: 自研弹出菜单声明 ARIA 菜单语义并支持方向键 roving 聚焦

自研弹出菜单（日志右键菜单、添加图层菜单及其高亮色板子菜单）SHALL 声明 `role="menu"` 与可访问名称，全部可操作菜单项 SHALL 声明 `role="menuitem"`；打开时 SHALL 聚焦首个菜单项并建立 roving tabindex，使任一时刻仅当前激活项 `tabIndex=0`、其余菜单项 `-1`。菜单容器 SHALL 响应 `ArrowDown`/`ArrowUp` 在菜单项间循环聚焦、`Home`/`End` 聚焦首/末项；触发按钮 SHALL 声明 `aria-haspopup="menu"` 并随菜单开合同步 `aria-expanded`。焦点态 SHALL 在明暗主题下使用主题 token 保持可见。

#### Scenario: 添加图层菜单语义与触发状态

- **WHEN** 用户点击“添加图层”触发按钮
- **THEN** 触发按钮 `aria-expanded` 变为 `true` 且声明 `aria-haspopup="menu"`
- **AND** 展开的菜单暴露 `role="menu"` 与可访问名称“添加图层”，每个可操作按钮暴露 `role="menuitem"`

#### Scenario: 方向键循环与唯一 roving tabindex

- **WHEN** 添加图层菜单打开且焦点位于首个菜单项，用户按下 ArrowDown、End、Home 或 ArrowUp
- **THEN** 焦点按菜单项顺序循环移动（首项向上回绕到末项），不落入分组标题等非菜单项
- **AND** 菜单内始终只有一个 `role="menuitem"` 的 `tabIndex=0`

#### Scenario: 高亮色板子菜单语义

- **WHEN** 日志右键菜单中的“高亮”子菜单展开
- **THEN** 色板容器暴露 `role="menu"` 与可访问名称“高亮颜色”，色块按钮暴露 `role="menuitem"`
- **AND** 右键菜单的方向键/Home/End 与 Tab 循环可覆盖色板子项

#### Scenario: 浅色主题焦点与菜单对比度

- **WHEN** 浅色主题下打开添加图层菜单并聚焦菜单项
- **THEN** 菜单背景、文字与焦点可见态使用浅色主题 token 且保持可读对比度

### Requirement: 高亮色板子菜单支持层次化键盘开合与逐层关闭

高亮色板子菜单 SHALL 支持层次化键盘开合：焦点位于“高亮”触发项时，按下 `ArrowRight`、`Enter` 或 `Space` SHALL 展开子菜单并把焦点移入首个色块；子菜单内按下 `ArrowLeft` SHALL 仅收起子菜单并把焦点归还触发项，父级右键菜单 MUST 保持打开。子菜单展开且焦点位于高亮菜单内时，按下 `Escape` SHALL 仅收起子菜单、归还触发项焦点并阻止父级全局/文档级 Escape 处理器关闭整棵菜单；子菜单已收起时再次按下 `Escape` SHALL 关闭整棵右键菜单。鼠标悬停或点击展开 MUST NOT 抢走已聚焦元素。

#### Scenario: ArrowRight 进入小菜单

- **WHEN** 右键菜单打开且焦点位于“高亮”触发项，用户按下 `ArrowRight`（或 `Enter`/`Space`）
- **THEN** 色板子菜单展开、触发项 `aria-expanded=true`
- **AND** 焦点移动到子菜单首个色块

#### Scenario: ArrowLeft 逐层返回

- **WHEN** 焦点位于展开的高亮色板子菜单色块上，用户按下 `ArrowLeft`
- **THEN** 子菜单收起且触发项 `aria-expanded=false`
- **AND** 焦点回到“高亮”触发项，右键菜单仍保持打开

#### Scenario: Escape 逐层关闭且不触发全局放行

- **WHEN** 高亮色板子菜单展开且焦点位于其色块上，用户按下 `Escape`
- **THEN** 仅子菜单收起且焦点回到触发项，父级菜单保持打开
- **AND** 全局/文档级 Escape 监听不收到该事件
- **WHEN** 子菜单已收起后用户再次按下 `Escape`
- **THEN** 整棵右键菜单关闭并按既有规则归还焦点
