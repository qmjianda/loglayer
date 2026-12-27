# layer-interaction Specification

## Purpose
定义图层作为日志分析主交互手段的完整交互契约：创建路径（右键色板 / 快捷键）、颜色选择器能力、图层项信息显示、选中与重命名语义、配置生效策略，确保"从看到日志到图层生效"<5 秒且视线不离开正文。

## Requirements

### Requirement: 图层项信息显示

系统 SHALL 在图层列表中每个图层的标题行显示：用户配置的颜色标识（HIGHLIGHT/ROWTINT 等含颜色配置的图层显示真实配置色，而非类型写死色）、匹配文本预览（取配置中的匹配模式文本，超宽截断）、匹配计数徽章（既有）。

#### Scenario: 高亮图层显示配置色与匹配文本

- **WHEN** 一个高亮图层配置了红色与匹配文本 "ERROR"
- **THEN** 图层标题行显示红色标识与 "ERROR" 文本预览
- **AND** 显示匹配计数徽章

#### Scenario: 颜色跟随配置变更

- **WHEN** 用户在属性区修改图层颜色
- **THEN** 图层标题行的颜色标识即时更新为新的配置色

### Requirement: 右键创建带色高亮

系统 SHALL 在日志正文右键菜单的"高亮"项提供子菜单色板（含推荐色与最近使用色），用户点选颜色即创建以选中文本为匹配模式的带色高亮图层并生效。

#### Scenario: 右键一步创建带色高亮

- **WHEN** 用户在日志正文选中文本并右键，在"高亮"子菜单选择一个颜色
- **THEN** 系统创建高亮图层（匹配模式 = 选中文本，颜色 = 所选色）并启用
- **AND** 日志正文中匹配文本立即按所选色高亮

#### Scenario: 子菜单含最近使用色

- **WHEN** 用户展开"高亮"子菜单色板
- **THEN** 色板包含推荐色与最近使用色（最近使用色置顶）

### Requirement: 快捷键高亮选中文本

系统 SHALL 提供快捷键（`Ctrl+Shift+H`）将当前选中文本直接创建为高亮图层，颜色使用最近使用色（无最近使用色时用默认推荐色），不打开任何面板。

#### Scenario: 快捷键创建高亮

- **WHEN** 用户在日志正文选中文本并按下 Ctrl+Shift+H
- **THEN** 系统创建以选中文本为匹配模式的带色高亮图层并生效
- **AND** 颜色为最近使用色（无历史时用默认色）

#### Scenario: 快捷键不与其他命令冲突

- **WHEN** 应用启动且用户按下 Ctrl+Shift+H
- **THEN** 触发"高亮选中文本"且不触发其他命令

### Requirement: 颜色选择器能力

系统 SHALL 提供升级版颜色选择器：两行 16 色推荐色板（8 色 × 2 明暗梯度）、HEX 输入框、最近使用 8 色（全局 localStorage 持久化，跨会话保留）、取色器按钮（浏览器/运行时支持 EyeDropper 时显示，否则隐藏）。

#### Scenario: 推荐色板快速选色

- **WHEN** 用户打开颜色选择器
- **THEN** 显示两行 16 色推荐色板，点选即应用

#### Scenario: 最近使用色跨会话保留

- **WHEN** 用户选择一个颜色后关闭应用，再次启动打开颜色选择器
- **THEN** 该颜色出现在最近使用色区域

#### Scenario: HEX 输入精确控制

- **WHEN** 用户在 HEX 输入框输入合法十六进制颜色值
- **THEN** 颜色选择器应用该颜色

### Requirement: 配置生效策略

系统 SHALL 规定配置修改的生效时机：视觉层（HIGHLIGHT/ROWTINT/LEVEL 等前端计算层）配置修改实时生效；数据层（FILTER/TRANSFORM 等后端执行层）配置输入防抖（约 400ms）后触发后端重算。

#### Scenario: 视觉层实时生效

- **WHEN** 用户修改一个高亮图层的颜色或不透明度
- **THEN** 日志正文视觉效果即时更新，无需等待

#### Scenario: 数据层防抖重算

- **WHEN** 用户连续修改一个过滤图层的匹配模式
- **THEN** 输入停止约 400ms 后触发一次后端重算

### Requirement: 新建图层后聚焦配置

系统 SHALL 在通过任何入口新建图层后，自动选中该图层（列表滚动使该项可见），且属性区配置表单的匹配文本输入框获得焦点。

#### Scenario: 新建后自动选中并聚焦

- **WHEN** 用户通过右键 / 快捷键 / 添加菜单创建图层
- **THEN** 新图层被选中并可见
- **AND** 属性区匹配文本输入框获得焦点

### Requirement: 图层选中与取消选中语义

系统 SHALL 规定：单击图层项选中；再次单击已选中的图层保持选中（MUST NOT 取消选中）；取消选中仅通过配置区关闭按钮、Escape 键或点击图层列表空白区域；单击不触发折叠（折叠/展开仅通过箭头按钮）；重命名通过双击标题或悬停铅笔图标进入编辑（Enter 提交、Escape 取消）。

#### Scenario: 单击选中且再击保持选中

- **WHEN** 用户单击一个未选中的图层项
- **THEN** 该图层被选中，属性区显示其配置表单
- **AND** 用户再次单击该已选中的图层项
- **THEN** 该图层仍保持选中，属性区继续显示其配置表单

#### Scenario: 明确方式取消选中

- **WHEN** 用户点击配置区标题栏的关闭按钮，或焦点在操作台内按下 Escape，或点击图层列表空白区域
- **THEN** 当前图层取消选中，属性区显示配置空态提示
- **AND** 不显示文件摘要

#### Scenario: 双击与铅笔重命名

- **WHEN** 用户双击图层标题，或点击悬停出现的铅笔图标
- **THEN** 标题进入编辑状态，Enter 提交、Escape 取消

#### Scenario: 折叠仅走箭头

- **WHEN** 用户点击图层的箭头按钮
- **THEN** 图层折叠/展开切换
- **AND** 单击图层项本身不改变折叠状态

### Requirement: 编辑态 Escape 仅退出当前编辑

图层重命名或预设命名输入框处于编辑态时，按 Escape SHALL 只取消当前编辑/关闭浮层，不得冒泡触发取消选中图层或关闭配置区。

#### Scenario: 重命名按 Escape

- **WHEN** 用户进入图层重命名编辑并按下 Escape
- **THEN** 重命名输入框关闭且名称不变
- **AND** 当前图层仍保持选中，配置区保持显示

#### Scenario: 保存预设按 Escape

- **WHEN** 用户打开“保存为预设”浮层并在输入框按下 Escape
- **THEN** 浮层关闭且不保存
- **AND** 当前图层仍保持选中

### Requirement: 选中图层状态与当前文件一致

系统 SHALL 在激活文件切换时清空图层选中状态；当前文件图层集合不再包含选中图层（删除、撤销/重做、恢复缺失）时 MUST 自动清空选中，避免悬空选中或跨文件同 id 误选。

#### Scenario: 切换文件清空选中

- **WHEN** 用户在文件 A 选中图层后切换到文件 B
- **THEN** 选中状态清空，配置区显示空态
- **AND** 即使文件 B 存在同 id 图层也不会被误选中

#### Scenario: 选中图层被删除后清空

- **WHEN** 当前选中图层被删除（包括删除包含它的分组）或撤销后不再存在
- **THEN** 选中状态自动清空，配置区回到空态
- **AND** 不会保留指向不存在图层的 id

### Requirement: JSON 字段入口避免重复创建等价图层

通过检视台 JSON 字段/候选值入口点击创建 JSON 字段过滤或高亮图层时，若已存在匹配条件等价的图层，系统 SHALL 选中并启用该已有图层而不是新增重复图层；仅当不存在等价图层时创建新图层。

#### Scenario: 重复点击同一字段

- **WHEN** 当前文件已存在 `field=level, operator=exists` 的 JSON 字段过滤图层，用户再次点击字段 `level`
- **THEN** 不新增重复图层
- **AND** 选中并启用已有图层（含其父分组如被禁用）

#### Scenario: 重复点击候选值

- **WHEN** 已存在相同 field/operator/value 的 JSON 字段过滤图层，用户点击同一候选值
- **THEN** 选中已有图层，不新增重复图层

#### Scenario: 不同条件仍创建新图层

- **WHEN** 点击的字段/条件与现有图层不匹配
- **THEN** 创建新的 JSON 字段过滤/高亮图层

### Requirement: 等级图层术语统一

系统 SHALL 在用户可见文案与新建图层默认名称中统一使用“等级”（与后端图层显示名“等级图层”一致）；新建 LEVEL 图层默认名 MUST 为“等级”，帮助文档与 README 中的过滤描述 MUST 使用“按等级过滤”，不得在同一功能中混用“级别/等级”。

#### Scenario: 新建等级图层名称

- **WHEN** 用户通过“添加图层”或预设以外入口新建 LEVEL 图层
- **THEN** 图层默认名称为“等级”，过滤条显示“等级：ERROR”等一致文案
- **AND** 历史已保存的“级别”图层名称保持不变

#### Scenario: 帮助文档术语一致

- **WHEN** 用户查看 HelpPanel 或 README
- **THEN** 等级过滤说明统一使用“等级”术语
- **AND** 不再出现“日志级别统计”过期说明

### Requirement: 书签异步加载请求竞态约束

书签加载 SHALL 只应用当前激活文件、当前 generation 且最新一次请求的结果；旧文件或同一文件较早请求的迟到响应 MUST NOT 覆盖较新书签/预览，也 MUST NOT 提前关闭加载态。切换到无文件时 SHALL 清空书签与预览并关闭加载态。

#### Scenario: 同一文件重复刷新乱序返回

- **WHEN** 同一文件先后发起两次书签加载请求，第二次先返回新书签、第一次后返回旧书签
- **THEN** 界面保留第二次请求的书签与预览
- **AND** 旧响应被丢弃

#### Scenario: 切换文件后旧请求不关闭新文件加载态

- **WHEN** 文件 A 请求未完成时切换到文件 B（B 请求进行中），A 的响应随后返回
- **THEN** 文件 A 的响应被丢弃
- **AND** 文件 B 的 isLoading 保持为 true 直到 B 自身请求结束

#### Scenario: 切换到无文件清理状态

- **WHEN** 当前激活文件变为 null
- **THEN** 书签与预览清空且 isLoading 关闭
- **AND** 在途旧请求返回后不再写入状态

### Requirement: 嵌套文件夹启停递归级联

文件夹启用/禁用 SHALL 递归级联到任意深度的所有后代图层（嵌套子文件夹及其子层）；后端构建处理/渲染层实例与触发统计、watch 重算时 MUST 仅使用祖先链路全部启用的图层；过滤条件汇总条仅展示有效启用的过滤层。

#### Scenario: 关闭外层文件夹禁用所有后代

- **WHEN** 存在外层文件夹 → 内层文件夹 → 孙图层的嵌套结构，外层文件夹为启用状态
- **THEN** 用户关闭外层文件夹后，内层文件夹与孙图层的 enabled 均为 false
- **AND** 孙图层不再参与后端管线或前端渲染/过滤条展示

#### Scenario: 重新启用外层文件夹

- **WHEN** 关闭外层文件夹后再次启用
- **THEN** 内层文件夹与孙图层恢复 enabled 为 true

#### Scenario: 脏数据防御（祖先禁用、子层 enabled）

- **WHEN** 持久化/旧数据中存在祖先文件夹 disabled 而孙层 enabled=true
- **THEN** 后端不构建该孙层实例，不参与管线
- **AND** FilterBar 不展示该过滤层，前端渲染计划同样忽略

### Requirement: 删除文件夹递归清理所有后代

删除文件夹图层 MUST 递归删除任意深度的所有后代图层（嵌套子文件夹及其子层），不得残留指向已删除父节点的孤儿图层；删除单个普通图层只删除自身；删除当前选中层（含被连带删除的后代）后选中状态清空。

#### Scenario: 删除外层文件夹清理嵌套后代

- **WHEN** 存在外层文件夹 → 内层文件夹 → 孙图层结构
- **THEN** 删除外层文件夹后，内层文件夹与孙图层一并移除
- **AND** 其它顶层图层保留且不受影响

#### Scenario: 删除孙图层不影响父文件夹

- **WHEN** 用户删除嵌套结构中的孙图层
- **THEN** 仅该孙图层被移除
- **AND** 其父/外层文件夹与其它兄弟层保持不变

#### Scenario: 删除当前选中文件夹后清空选中

- **WHEN** 当前选中的文件夹（或其子孙层在删除后不复存在）被删除
- **THEN** selectedLayerId 自动清空，配置区回到空态

### Requirement: 范围配置控件忠实展示当前值

动态配置表单的 `range` 控件 SHALL 优先展示配置中的有限数值（包括合法 `0`），配置缺值时使用图层 schema 的 `field.value` 默认值（无默认则 100），并夹取到 `min/max` 范围；滑块位置与文本读数 MUST 使用同一有效值。MUST NOT 使用 `value || 100` 将 0 误判为缺失或忽略图层默认值。

#### Scenario: 不透明度为 0

- **WHEN** HIGHLIGHT 图层配置 `opacity=0` 且 schema `min=0,max=100,value=100`
- **THEN** 滑块值为 0，读数显示 `0%`

#### Scenario: 缺值采用图层默认值

- **WHEN** ROWTINT/JSON 高亮配置缺少 opacity 且 schema `min=5,max=50,value=20`
- **THEN** 滑块值为 20，读数显示 `20%`

#### Scenario: 越界值夹取到范围

- **WHEN** 配置 opacity 为 999 且 `max=50`
- **THEN** 滑块与读数均显示 50%

### Requirement: 颜色配置控件对脏值与缺省值安全回退

动态配置表单的颜色控件 SHALL 只把非空字符串作为当前颜色展示；配置值为 `null`、对象、数字或空串时 MUST 回退默认色 `#3b82f6` 且不得抛异常。颜色字段配置缺省时 SHALL 使用图层 schema 的 `field.value` 默认色（无默认则 `#3b82f6`）。色板选中态、系统取色器值与色块背景 MUST 使用同一归一化颜色。

#### Scenario: 持久化颜色为 null

- **WHEN** 图层配置 `color=null` 被渲染到颜色控件
- **THEN** 控件显示默认色 `#3B82F6`
- **AND** 默认色板为选中态
- **AND** 渲染不抛异常

#### Scenario: 颜色字段缺省采用图层默认色

- **WHEN** ROWTINT/JSON 高亮配置缺少 `color` 且 schema `value='#ef4444'`
- **THEN** 颜色控件显示 `#EF4444`

#### Scenario: 对象脏值不崩溃

- **WHEN** 图层配置 `color` 为对象等非字符串值
- **THEN** 颜色控件回退到 schema 默认色或内置默认色，配置表单保持可用

### Requirement: 后端处理管线按祖先链有效启用过滤图层

`parse_layers`/计划/转换/watch 重算 MUST 仅使用有效启用的图层：图层自身 `enabled=true`、非 `isSystemManaged`、祖先 `groupId` 链全部存在且启用且不成环；父节点缺失（孤儿）按自身启用处理；祖先成环视为无效。脏数据或旧持久化中祖先文件夹禁用而子/孙层 `enabled=true` 时，MUST NOT 参与过滤/转换计划与 watch 刷新，MUST 与前端渲染计划及 FilterBar 一致。

#### Scenario: 祖先文件夹禁用时孙过滤层不生效

- **WHEN** 图层 JSON 为外层 FOLDER `enabled=false` → 内层 FOLDER `enabled=true` → 孙层 FILTER `enabled=true, query=ERROR`
- **THEN** `compute_base_visible` 返回 `None`（全部行可见），不应用孙层过滤
- **WHEN** 外层文件夹 `enabled=true`
- **THEN** 孙层按 `ERROR` 过滤生效

#### Scenario: 环与系统托管处理层

- **WHEN** 两个文件夹 `groupId` 互相指向成环并挂着子 FILTER，或 FILTER 标记 `isSystemManaged=true`
- **THEN** 相关过滤层均视为无效，不参与计划过滤

### Requirement: 宿主图层统计事件驱动计数徽章与 Overview Ruler 分布

在视图/搜索/装饰层/编码/监视刷新提交后，宿主 MUST 异步计算并向订阅客户端发布 `statsFinished` 事件：`stats` 以图层 id 为键，为启用且带查询/等级条件的图层及非空搜索（键 `search`）给出匹配 `count` 与 20 桶归一化分布 `distribution`。FILTER/LEVEL 统计 MUST 同时满足其前置 FILTER/LEVEL 父条件且自身作为后续统计的父条件；渲染层（HIGHLIGHT/ROWTINT）统计同样受前置过滤约束但不约束后续图层。禁用或缺失 id 的图层 MUST NOT 出现；匹配 MUST 基于源编码解码后的文本与既有整词/大小写/正则语义。统计任务 MUST 带序列栅栏：会话已被新视图/关闭/替换时过期结果 MUST NOT 发布。前端客户端 MUST 将事件转换为既有 `statsFinished(fileId, statsJson)` 信号，使现有图层计数徽章与 Overview Ruler 获得真实数据。

#### Scenario: 图层计数包含前置过滤与搜索

- **WHEN** 5 行日志依次为 `ERROR Database Timeout`、`ERROR Database`、`INFO Database`、`ERROR Timeout`、`ERROR Other`，应用 FILTER(`ERROR`)、HIGHLIGHT(`Database`) 并搜索 `Database`
- **THEN** 发布统计中 `l1.count=4`、`l2.count=2`、`search.count=3`
- **AND** 各分布长度为 20，命中的桶按最大桶归一化为 1.0，未命中桶为 0

#### Scenario: 禁用图层不统计且不同编码按解码文本匹配

- **WHEN** FILTER 图层被禁用或 GBK 日志用整词模式匹配 `ERROR`
- **THEN** 禁用图层不出现在统计键中
- **AND** UTF-8/GBK 等源按解码后的字符判断整词边界并正确计数

#### Scenario: 装饰层同步刷新统计

- **WHEN** 应用视图后通过 `SetDecorations` 仅保留新的 HIGHLIGHT(`Timeout`)
- **THEN** 新 `statsFinished` 不再包含已移除图层
- **AND** 当前搜索与保留查询图层的计数正确

#### Scenario: 前端事件桥接

- **WHEN** WebSocket 收到 `statsFinished` 事件 `{fileId, stats}`
- **THEN** `fileBridge.statsFinished` 信号以文件 id 与 `JSON.stringify(stats)` 负载触发

### Requirement: 前端统计快照整体替换避免陈旧图层分布

收到 `statsFinished(fileId, stats)` 时，前端 MUST 用该完整快照替换目标文件的 `layerStats`，MUST NOT 与旧 `layerStats` 合并；同时 MUST 保留该文件已有其它缓存字段（如 `searchMatchCount`）且不影响其它文件。被移除/禁用图层或清空搜索后的键 MUST 从 `layerStats` 消失，Overview Ruler 与图层计数徽章不再显示陈旧分布。

#### Scenario: 删除图层或清空搜索后不残留

- **WHEN** 文件 `f1` 旧统计含 `l1` 与 `search`，新快照仅含 `l1`
- **THEN** 更新后 `f1.layerStats` 仅含 `l1`
- **AND** `search` 不再出现在 Overview Ruler/图层统计中

#### Scenario: 保留其它文件与搜索计数

- **WHEN** 更新 `f1` 的统计快照且 `f1.searchMatchCount=3`、另有 `f2` 缓存
- **THEN** `f1.searchMatchCount` 保持 3，`f2` 缓存不变，且新快照对象不与传入 map 共享引用

### Requirement: 前端图层有效启用对祖先环与超深链安全

前端 `isLayerEffectivelyEnabled` 判断文件夹级联 MUST 与后端 `parse_layers` 一致：任意祖先节点禁用或系统托管、祖先链表存在环（含自引用）或深度超过 64 时 MUST 返回 `false` 且不得无限递归/栈溢出；父节点缺失（孤儿）按自身 `enabled` 判断，无父级且自身启用返回 `true`。

#### Scenario: 文件夹循环引用不崩溃

- **WHEN** 图层列表中文件夹 `a.groupId="b"`、`b.groupId="a"`，或文件夹自引用 `self.groupId="self"`
- **THEN** 调用 `isLayerEffectivelyEnabled` 不抛出异常
- **AND** 返回 `false`（其子图层同样返回 `false`）

#### Scenario: 超深链与正常级联

- **WHEN** 祖先链正常启用且嵌套深度不超过 64，或父文件夹缺失且子图层自身启用
- **THEN** 返回 `true`
- **AND** 任一祖先禁用时返回 `false`

### Requirement: 最近使用色读取规范化

从 `localStorage` 读取最近使用色时 MUST 逐条校验：仅保留合法 6 位 HEX 颜色字符串并归一为小写；MUST 按首次出现顺序去重；结果 MUST 最多保留 `RECENT_COLORS_LIMIT`（8）条；非数组载荷、非法颜色与非字符串条目 MUST 被丢弃，不得抛异常。添加同色（含大小写不同写法）时 MUST 只保留一条并置顶。

#### Scenario: 损坏存储归一为小写去重前 8 条

- **WHEN** 存储的最近使用色数组含 `#EF4444`、`#ef4444`、非法字符串、多条大写 HEX 与超过 8 条有效颜色
- **THEN** `getRecentColors()` 返回小写归一、去重后的前 8 条合法颜色
- **AND** 非法与非字符串条目被丢弃

#### Scenario: 归一后添加同色去重置顶

- **WHEN** 存储含大写 `#EF4444`，随后调用 `addRecentColor('#ef4444')`
- **THEN** 最近使用色中 `#ef4444` 只出现一次且位于首位，列表不超过 8 条
