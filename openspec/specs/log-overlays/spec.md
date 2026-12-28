# log-overlays Specification

## Purpose
让日志区域的自研浮层与结果列表在主题、键盘、边界避让和大结果集场景下达到可日常使用的完成度。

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
