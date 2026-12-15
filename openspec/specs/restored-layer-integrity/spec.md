# restored-layer-integrity Specification

## Purpose

工作区恢复图层时按 id 去重并保留首条；groupId 必须指向同一恢复列表中的 FOLDER 图层，否则清空并保留在顶层；非法条目过滤、config 补齐与默认折叠行为不变。

## Requirements

### Requirement: 恢复图层 ID 唯一且父子关系有效

工作区恢复图层时 SHALL 按 `id` 去重并保留首条；`groupId` MUST 指向同一恢复列表中的 FOLDER 图层，否则清空该 `groupId` 并把图层保留在顶层。非法条目过滤、config 补齐与默认折叠行为 MUST 保持不变。

#### Scenario: 重复 ID

- **WHEN** 保存的图层包含两个 `id="dup"`
- **THEN** 只恢复第一条

#### Scenario: 孤立 groupId

- **WHEN** 子图层 `groupId` 指向不存在的图层
- **THEN** 清空 groupId 并保留该图层

#### Scenario: groupId 指向非文件夹

- **WHEN** 子图层 `groupId` 指向 HIGHLIGHT 图层
- **THEN** 清空 groupId

#### Scenario: 合法父子关系

- **WHEN** 子图层 groupId 指向同一列表中的 FOLDER
- **THEN** 保留 groupId
