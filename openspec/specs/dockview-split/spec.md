# dockview-split Specification

## Purpose
TBD - created by archiving change dockview-split-panes. Update Purpose after archive.

## Requirements

### Requirement: dockview 承载分屏渲染

系统 SHALL 使用 dockview 的 `DockviewReact` 渲染日志查看区域，面板以基于路径的稳定 id 标识，而非每次会话变化的 fileId。

#### Scenario: 面板渲染

- **WHEN** 应用加载且存在已打开的文件
- **THEN** 系统经 dockview 渲染每个文件为一个 `logViewer` 面板
- **AND** 每个面板经 `params` 携带其基于路径的稳定 id 与 `uri`

#### Scenario: 面板标识稳定

- **WHEN** 应用为同一文件创建面板
- **THEN** 面板 id 基于文件路径生成且跨会话稳定
- **AND** 布局保存/恢复后仍能命中同一面板

#### Scenario: 拖拽分屏

- **WHEN** 用户拖拽面板或触发分屏命令
- **THEN** 系统经 dockview 创建嵌套或并排面板
- **AND** 每个面板可独立关闭、移动、调整大小

### Requirement: 面板生命周期驱动激活文件

系统 SHALL 通过 dockview 的 `onDidActiveChange` 更新当前激活文件的 `activeFileId`，不再依赖自研 `panes` 数组。

#### Scenario: 切换激活面板

- **WHEN** 用户点击或激活某个面板
- **THEN** 系统将 `activeFileId` 更新为该面板的 `fileId`
- **AND** 依赖 `activeFileId` 的 UI（侧边栏、状态栏、搜索）随之更新

#### Scenario: 关闭面板

- **WHEN** 用户关闭一个面板
- **THEN** 系统释放该面板对应文件的会话（在无其他引用时）
- **AND** 若关闭的是激活面板，激活状态转移到剩余面板或清空

### Requirement: 布局持久化

系统 SHALL 将 dockview 布局（分屏结构、叠放、面板位置与激活状态）持久化到统一工作区存储，而非浏览器 localStorage。

#### Scenario: 布局保存

- **WHEN** 用户调整分屏布局（拖拽、增删面板）
- **THEN** 系统经 dockview `toJSON` 保存布局到统一工作区存储

#### Scenario: 布局恢复

- **WHEN** 应用启动且存在已保存布局
- **THEN** 系统经 `fromJSON` 恢复面板布局
- **AND** 恢复失败时回退到默认单面板布局

#### Scenario: 刷新后布局一致

- **WHEN** 用户打开若干文件（叠放或分屏）后刷新页面并重新打开工作区
- **THEN** 布局与刷新前一致恢复
- **AND** 不因 fileId 变化产生错误的分屏

#### Scenario: 布局随工作区迁移

- **WHEN** 用户复制 `.loglayer/` 到另一台机器并打开
- **THEN** 布局随工作区存储恢复
- **AND** 不依赖原浏览器的 localStorage

### Requirement: 现有 LogViewer 面板复用

系统 SHALL 在 dockview 面板中渲染现有的 `LogViewer` 组件，不得重写或替换其交互逻辑。

#### Scenario: 面板内渲染

- **WHEN** 一个 `logViewer` 面板激活
- **THEN** 该面板渲染现有 `LogViewer`，传入其 fileId 对应的行数、搜索、书签等数据
- **AND** `LogViewer` 的选择、右键、书签、CJK 测量等行为保持不变

### Requirement: 外部打开入口接入 dockview

系统 SHALL 将文件打开入口（文件树点击、命令面板、拖放）迁移到 dockview API。

#### Scenario: 打开文件

- **WHEN** 用户在文件树点击或拖放一个文件到编辑器区
- **THEN** 系统经 dockview 打开（或激活已存在的）对应面板
- **AND** 新文件加入文件列表并加载

#### Scenario: 空面板兜底

- **WHEN** 没有已打开的面板
- **THEN** 系统显示一个默认的空编辑器占位，而非空白区域

### Requirement: 标签页面板操作菜单

系统 SHALL 在 dockview 标签页右键时显示中文操作菜单，至少包含：向右分屏、向下分屏、复制文件路径、关闭、关闭其他、关闭全部。菜单项在不可用时应禁用，而不是静默失败。

#### Scenario: 打开标签页菜单

- **WHEN** 用户右键点击任一已打开文件的标签页
- **THEN** 系统显示包含分屏、复制路径和关闭操作的菜单
- **AND** 菜单项使用当前界面语言（中文）

#### Scenario: 向右分屏

- **WHEN** 用户对当前标签页选择“向右分屏”
- **THEN** 系统在右侧新建一个 dockview 组，并以相同文件渲染一个独立日志面板
- **AND** 两个面板均可独立滚动、搜索和关闭
- **AND** 新布局随工作区持久化

#### Scenario: 向下分屏

- **WHEN** 用户对当前标签页选择“向下分屏”
- **THEN** 系统在下方新建一个 dockview 组并渲染同一文件
- **AND** 新面板成为激活面板

#### Scenario: 复制文件路径

- **WHEN** 用户选择“复制文件路径”
- **THEN** 系统将面板对应的源文件绝对路径写入剪贴板
- **AND** 显示复制成功提示
- **AND** 面板没有文件路径时该菜单项禁用

#### Scenario: 关闭其他与关闭全部

- **WHEN** 用户选择“关闭其他”
- **THEN** 系统只保留当前标签页所在组中的当前面板，关闭同一组内其他面板
- **WHEN** 用户选择“关闭全部”
- **THEN** 系统关闭所有日志面板并显示空编辑器占位

### Requirement: 面板操作的命令与快捷键

系统 SHALL 在命令面板注册分屏和关闭当前面板命令，并为分屏提供键盘快捷键。关闭当前面板不得使用浏览器保留的 `Ctrl/Cmd + W`。

#### Scenario: 快捷键分屏

- **WHEN** 用户按下 `Ctrl/Cmd + \`
- **THEN** 当前激活面板向右分屏
- **WHEN** 用户按下 `Ctrl/Cmd + Shift + \`
- **THEN** 当前激活面板向下分屏

#### Scenario: 关闭当前面板

- **WHEN** 用户按下 `Alt + W` 或执行“关闭当前面板”命令
- **THEN** 当前激活面板关闭
- **AND** 若该文件已无其他面板引用，则释放其文件会话

### Requirement: 分屏激活面板同步

系统 SHALL 在任一分屏 group 被激活时同步 active panel，使侧边栏搜索、find widget、检查器与快捷键指向该 group 的当前面板。

#### Scenario: 激活右侧分屏

- **WHEN** 两个 group 均已有 active tab，用户点击右侧 group
- **THEN** activePanelId 更新为右侧面板
- **AND** 搜索输入显示右侧面板的查询

#### Scenario: 激活左侧分屏

- **WHEN** 用户从右侧切回左侧 group
- **THEN** 搜索与检查器恢复左侧面板状态
