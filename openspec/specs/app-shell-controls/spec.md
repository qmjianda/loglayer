# app-shell-controls Specification

## Purpose
让应用外壳（顶部栏、状态栏、设置与反馈）展示真实状态，并提供与常见日志/编辑器工具一致的可操作控件和主题对比度。

## Requirements

### Requirement: 顶部命令入口与分屏按钮

系统 SHALL 在顶部标题栏提供命令搜索入口和当前面板分屏按钮，使用户无需打开命令面板即可发现主要操作。命令入口 SHALL 在标题栏可用宽度内水平居中，不因左右控件宽度不同而偏移。

#### Scenario: 命令搜索入口

- **WHEN** 用户点击顶部栏的命令搜索入口
- **THEN** 命令面板打开并聚焦搜索框
- **AND** 入口显示当前平台的命令面板快捷键

#### Scenario: 命令入口居中

- **WHEN** 应用以桌面宽度渲染且命令入口可见
- **THEN** 入口中心与标题栏中心的水平偏差不超过 2 像素
- **AND** 左侧品牌与右侧文件/分屏控件不与入口重叠

#### Scenario: 顶部栏分屏

- **WHEN** 存在激活日志面板且用户点击顶部栏分屏按钮
- **THEN** 当前面板向右分屏
- **WHEN** 没有激活面板
- **THEN** 分屏按钮禁用

### Requirement: 帮助文档不覆盖侧栏视图

系统 SHALL 将帮助文档作为主内容区域视图展示，打开或关闭帮助时不得替换、卸载或清空侧栏当前视图；用户仍可通过侧栏图标切换主内容。

#### Scenario: 打开帮助保留侧栏

- **WHEN** 侧栏正在显示工作区搜索、搜索或资源管理器
- **AND** 用户点击“帮助与 API”
- **THEN** 主内容区域切换为帮助文档
- **AND** 侧栏仍显示此前的视图与已加载内容

#### Scenario: 从帮助返回编辑器

- **WHEN** 帮助文档显示时用户点击资源管理器、搜索或工作区搜索图标
- **THEN** 主内容区域恢复日志编辑器
- **AND** 侧栏切换到对应视图

### Requirement: 状态栏展示真实状态与控制

系统 SHALL 在状态栏只展示真实可用的状态：当前文件行数、大小、当前行、选中统计、搜索匹配数、监视状态与后台任务状态。点击当前行信息 SHALL 打开跳转到行控件；不得展示固定列号或不可修改的伪下拉项作为可点击控件。状态栏 SHALL 展示当前文件的编码结果，并提供真实可用的编码选择器与“自动检测”选项。

#### Scenario: 点击行号跳转

- **WHEN** 用户点击状态栏的当前行信息
- **THEN** 跳转到行控件打开

#### Scenario: 显示选中统计

- **WHEN** 用户在日志视图中选中文本
- **THEN** 状态栏显示选中的行数与字符数
- **WHEN** 没有选中文本
- **THEN** 不显示选中统计

#### Scenario: 不展示伪 Tab Size 控件

- **WHEN** 状态栏渲染
- **THEN** 不出现可点击样式的 `Tab Size: 2` 或固定 `Col 1`

#### Scenario: 编码控件真实可用

- **WHEN** 有激活文件且状态栏渲染
- **THEN** 编码控件显示当前检测到的编码或手动选择的编码
- **AND** 控件提供自动检测与受支持编码选项
- **WHEN** 用户选择另一编码
- **THEN** 前端调用后端切换编码并在成功后反映新的编码状态
- **WHEN** 后端拒绝切换
- **THEN** 前端显示错误提示并保持当前编码显示

### Requirement: 设置面板只包含真实生效的配置

系统 SHALL 只展示已接入运行时行为的设置项。删除或隐藏当前架构不支持的设置：自动打开上次文件、记住窗口位置、文件编码、高亮全部匹配开关、虚拟滚动缓冲区、默认图层预设、打开时同步图层、后端服务器地址。

#### Scenario: 设置项有效性

- **WHEN** 用户打开设置面板
- **THEN** 每个可见设置项修改后都能影响对应运行时行为
- **AND** 不出现“文件编码”“记住窗口位置”“后端服务器地址”等未接线字段

#### Scenario: 保存与重置反馈

- **WHEN** 用户保存设置、恢复默认或清空缓存
- **THEN** 系统显示简短的成功提示
- **AND** 设置面板的未保存状态被清除

### Requirement: 复制操作有统一反馈

系统 SHALL 通过统一剪贴板封装执行复制，并在失败时使用回退方案。复制成功或失败 SHALL 给出非阻塞提示。

#### Scenario: 复制整行

- **WHEN** 用户在日志行菜单选择“复制整行”
- **THEN** 整行文本写入剪贴板
- **AND** 显示“已复制”提示

#### Scenario: 剪贴板 API 不可用

- **WHEN** `navigator.clipboard` 不可用或写入失败
- **THEN** 系统尝试使用临时文本框完成复制
- **AND** 返回明确的成功或失败结果

### Requirement: 明暗主题一致可读

系统 SHALL 使命令面板、快捷键面板、设置面板和帮助页在深色与浅色主题下均使用主题变量，保持文字、边框和背景的可读对比度；交互控件不得使用 emoji 作为功能图标。

#### Scenario: 浅色主题打开浮层

- **WHEN** 用户切换到浅色主题并打开命令面板、快捷键面板或设置
- **THEN** 浮层背景、文字和边框使用浅色主题 token
- **AND** 不出现深色背景配浅色文字导致的低对比度区域

#### Scenario: 功能图标

- **WHEN** 设置或状态栏渲染功能按钮
- **THEN** 使用 SVG/lucide 图标，不使用 emoji 作为可点击图标

### Requirement: CLI 文件与文件夹路径参数生效

系统 SHALL 在 `loglayer <paths...>` 启动时处理全部文件与文件夹路径：文件打开为标签页、文件夹设为当前工作区；相对路径按 CLI 调用进程当前目录归一化；不存在的路径或不在允许根目录内的路径 MUST 输出提示且不阻塞其余合法路径。已有 LogLayer 实例运行时，新 CLI 进程 SHALL 将路径转发给运行中实例生效，而不是静默忽略。

#### Scenario: 新实例打开单个或多个文件

- **WHEN** 用户运行 `loglayer a.log b.log`
- **THEN** 两个文件全部被打开为后端会话并显示在编辑器标签中
- **AND** 相对路径按调用时工作目录解析为绝对路径

#### Scenario: 文件夹参数设为工作区

- **WHEN** 用户运行 `loglayer /path/to/workspace`
- **THEN** 前端工作区根目录切换为该文件夹
- **AND** 后端缓存/工作区存储切换到该目录

#### Scenario: 已有实例转发路径

- **WHEN** LogLayer 已在目标端口运行且用户再次执行 `loglayer file.log`
- **THEN** 新 CLI 进程把文件路径转发给运行中实例并打开该文件
- **AND** 若运行中实例已有前端连接则立即生效，否则在前端就绪时生效

#### Scenario: 缺失或不允许路径提示

- **WHEN** 路径不存在或超出 `--allowed-root`
- **THEN** 输出明确错误提示
- **AND** 其余合法路径仍正常打开

### Requirement: 启动就绪握手不丢失 CLI 路径事件

系统 SHALL 保证新实例启动时 CLI 路径在浏览器前端就绪后只应用一次，且前端 MUST 在 WebSocket 连接建立后再通知后端就绪，避免 `fileLoaded` / `workspaceOpened` 广播丢失；页面刷新 MUST NOT 重复打开已消费的 CLI 路径。

#### Scenario: 首次就绪消费待处理路径

- **WHEN** 新实例以文件/文件夹路径启动且前端首次调用 `/api/ready`
- **THEN** 待处理路径被应用并广播打开事件
- **AND** 再次调用 `/api/ready`（如页面刷新）不再重复应用

#### Scenario: WebSocket 建立后再就绪

- **WHEN** 前端初始化桥接并通知后端就绪
- **THEN** `ready()` 等待 WebSocket 打开（超时兜底）后再请求 `/api/ready`
- **AND** 后端随后广播的文件/工作区事件可被前端收到

### Requirement: 状态栏文件信息文案中文化

系统 SHALL 在状态栏使用中文标签展示当前文件行数与文件大小（如“100 行”“大小：1.5 KB”），不得混用 `Lines`、`Size:` 等英文标签；数字格式与编码/跳转/快捷键等既有控件保持不变。

#### Scenario: 行列数全量显示

- **WHEN** 当前文件已加载且可见行数等于总行数
- **THEN** 状态栏显示“100 行”形式的中文行数
- **AND** 不显示 `Lines` 英文标签

#### Scenario: 文件大小显示

- **WHEN** 当前文件已加载
- **THEN** 状态栏显示“大小：1.5 KB”形式的中文大小标签
- **AND** 不显示 `Size:` 英文标签

### Requirement: 输入态全局快捷键让位

当焦点位于 `<input>`、`<textarea>` 或 `contentEditable` 控件内时，图层撤销/重做（Ctrl/Cmd+Z / Shift+Z / Y）、跳转到行（Ctrl/Cmd+G）与书签导航（F2 / Shift+F2）等全局快捷键 MUST NOT 拦截浏览器/输入框原生行为或触发全局动作；Ctrl/Cmd+F 保持例外（任意焦点均聚焦查找框）。

#### Scenario: 输入框内文本撤销不被拦截

- **WHEN** 焦点位于搜索框或图层配置输入框内，用户按 Ctrl/Cmd+Z、Ctrl/Cmd+Shift+Z 或 Ctrl/Cmd+Y
- **THEN** 不触发图层 undo/redo
- **AND** 不调用 preventDefault，输入框原生文本撤销/重做正常

#### Scenario: 输入框内 Ctrl+G / F2 不触发全局动作

- **WHEN** 焦点位于输入框内按 Ctrl/Cmd+G 或 F2
- **THEN** 不打开跳转行浮层、不跳转书签

#### Scenario: 非输入态快捷键不受影响

- **WHEN** 焦点不在输入控件内按 Ctrl/Cmd+Z 或 Ctrl/Cmd+G
- **THEN** 图层撤销/打开跳转行浮层按原有行为执行

### Requirement: 打开文件按路径精确去重

按路径打开文件时，系统 SHALL 仅把规范化后绝对路径完全相同的已打开文件视为同一文件；相同 basename 不同目录或仅路径后缀重叠的绝对路径 MUST 打开为独立文件而非激活错误面板。对历史遗留的非绝对路径条目（如 CLI 裸文件名）可保留 basename 兼容匹配。

#### Scenario: 同名不同目录独立打开

- **WHEN** 已打开 `/tmp/a/app.log`，用户通过工作区搜索/最近文件打开 `/tmp/b/app.log`
- **THEN** 新增并激活 `/tmp/b/app.log` 对应文件
- **AND** 不切换到 `/tmp/a/app.log`

#### Scenario: 路径后缀重叠不误匹配

- **WHEN** 已打开 `/other/logs/app.log`，用户打开 `/logs/app.log`
- **THEN** 作为新文件打开，不把 `/other/logs/app.log` 当作同一文件

#### Scenario: 相同绝对路径去重

- **WHEN** 已打开 `/logs/app.log`，用户再次打开规范化后相同的绝对路径
- **THEN** 激活已有文件、不新增重复条目

#### Scenario: 遗留裸文件名兼容

- **WHEN** 已打开文件条目路径为非绝对的 `app.log`，用户打开 `/logs/app.log`
- **THEN** 按遗留兼容规则命中该条目并激活

### Requirement: 局部 Escape 消费隔离与全局 defaultPrevented 守卫

书签注释浮层、跳转行输入框、侧栏搜索框等局部组件处理 Escape SHALL 阻止事件冒泡，避免同时触发全局 Escape（收起查找条/清空搜索）；全局键盘监听 MUST 在事件已 `defaultPrevented` 时跳过后续快捷键处理。

#### Scenario: 书签注释浮层 Escape

- **WHEN** 焦点在书签注释输入框并按 Escape
- **THEN** 浮层关闭且事件不冒泡到 window 全局处理器

#### Scenario: 跳转行浮层 Escape

- **WHEN** 跳转行输入框聚焦并按 Escape
- **THEN** 浮层关闭且不触发全局 Escape 行为

#### Scenario: 侧栏搜索框 Escape

- **WHEN** 侧栏搜索框输入内容后按 Escape
- **THEN** 本地搜索被清空且全局处理器不重复执行

#### Scenario: 已 preventDefault 事件

- **WHEN** 任意处理器已对 Escape 调用 `preventDefault`
- **THEN** 全局快捷键监听不执行收起/清空逻辑

### Requirement: 命令面板默认选中可用命令

命令面板过滤结果变化或初始打开时，选中索引 SHALL 指向可用命令：若当前有界索引对应 `enabled === false` 的命令，MUST 自动落到首个可用命令索引；结果中没有任何可用命令时保持有界索引且不执行任何命令。用户直接按 Enter MUST 执行当前高亮的可用命令，禁用命令 MUST NOT 被高亮为选中项或被键盘执行。

#### Scenario: 首个匹配命令被禁用

- **WHEN** 过滤结果第一项 `enabled` 为 false 且第二项为可用命令
- **THEN** 第二项带 `aria-selected="true"`，第一项不被高亮
- **AND** 此时按 Enter 执行第二项命令，第一项禁用命令不执行

#### Scenario: 过滤变化导致原选中项变禁用

- **WHEN** 用户选中某索引后修改搜索词，使新过滤结果同一索引对应禁用命令
- **THEN** 选中索引自动移动到首个可用命令

#### Scenario: 全部命令禁用

- **WHEN** 过滤结果全部为禁用命令
- **THEN** 选中索引保持在有效范围内，按 Enter 不执行任何命令

### Requirement: 清理未使用 legacy MainLayout 组件与英文标题

应用外壳 SHALL 仅由实际挂载的 App 布局组件（SidebarView/EditorArea/InspectorDock/StatusBar）承担；源码 MUST NOT 保留未被引用的 `components/layouts/MainLayout.tsx` 死组件，也 MUST NOT 存在硬编码英文 `Show Sidebar` 标题。仓库 SHALL 提供源码契约测试扫描并防止此类 legacy 布局组件/文案回流。

#### Scenario: 源码契约扫描

- **WHEN** 运行前端源码契约测试扫描 `frontend/src` 非测试源文件
- **THEN** 不存在名为 `MainLayout.tsx` 的文件
- **AND** 不存在包含 `Show Sidebar` 文本的源文件

#### Scenario: 应用外壳功能不变

- **WHEN** 执行前端类型检查、构建与相关 E2E
- **THEN** 布局渲染与侧栏/侧栏折叠等既有行为保持正常
