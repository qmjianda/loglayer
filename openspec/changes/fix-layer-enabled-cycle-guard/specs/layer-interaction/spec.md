# Spec Delta

## ADDED Requirements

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
