# Spec Delta

## ADDED Requirements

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
