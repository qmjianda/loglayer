# Spec Delta

## MODIFIED Requirements

### Requirement: 图层预设管理

系统 SHALL 提供图层预设管理，入口迁移至"添加图层"下拉底部（预设分组：点击即应用、hover 显示删除、数量超过 8 时显示"管理预设"入口打开管理弹层）；"保存为预设"按钮保留在图层工具栏。预设应用采用合并语义（当前文件已有同 kind 图层则启用之，否则新增）。应用预设新建 FOLDER 与普通图层时 MUST 将预设内旧 FOLDER id 重映射为应用后的实际 FOLDER id，支持嵌套 FOLDER 且不依赖预设数组父子顺序；无法匹配到有效父 FOLDER 的新建图层 `groupId` MUST 回落到顶层（不产生指向不存在节点的不可见孤儿）。已有同名 FOLDER 或同类型同 name 图层保留合并/启用语义。

#### Scenario: 保存当前图层为预设

- **WHEN** 用户在图层工具栏点击"保存为预设"并输入预设名称确认
- **THEN** 当前文件全部图层（含类别、类型、启用状态）保存为命名预设
- **AND** 该预设出现在"添加图层"下拉的预设分组中

#### Scenario: 从添加下拉应用预设

- **WHEN** 用户打开"添加图层"下拉并点击预设分组中的一个预设
- **THEN** 同 kind 的现有图层被启用
- **AND** 预设中缺失的图层被新增
- **AND** 图层渲染效果即时生效

#### Scenario: 应用预设合并到当前文件

- **WHEN** 用户对文件 A 点击应用预设 P（P 中某图层与 A 现有图层同 kind）
- **THEN** 同 kind 的现有图层被启用
- **AND** P 中 A 缺失的图层被新增
- **AND** 图层渲染效果即时生效

#### Scenario: 应用含嵌套 FOLDER 的预设

- **WHEN** 用户应用包含外层 FOLDER、内层 FOLDER（`groupId` 指向外层）及子图层的预设
- **THEN** 新建内层 FOLDER 的 `groupId` 指向新建外层 FOLDER 的实际 id
- **AND** 子图层 `groupId` 指向新建内层 FOLDER 的实际 id
- **AND** 所有图层的 `groupId` 均指向实际存在的 FOLDER，列表递归渲染可见

#### Scenario: 预设数组子项先于父 FOLDER

- **WHEN** 预设中某子图层排列在其父 FOLDER 条目之前
- **THEN** 应用后该子图层仍挂到实际新建/复用的父 FOLDER 下

#### Scenario: 删除预设

- **WHEN** 用户 hover 预设项并点击删除按钮（或通过管理弹层删除）
- **THEN** 该预设从全局预设列表移除
- **AND** 其他文件仍可应用其余预设

#### Scenario: 预设管理弹层

- **WHEN** 预设数量超过 8 个
- **THEN** 添加下拉仅显示前 8 个预设与"管理预设"入口
- **AND** 管理弹层列出全部预设，支持应用与删除
