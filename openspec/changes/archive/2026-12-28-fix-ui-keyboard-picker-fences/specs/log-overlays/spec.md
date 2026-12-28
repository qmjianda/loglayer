## ADDED Requirements

### Requirement: JSON 树嵌套节点键盘事件不冒泡影响祖先

JSON 树节点键盘处理器 MUST 仅响应当前聚焦节点自身触发的按键事件，MUST NOT 响应嵌套子节点冒泡的键盘事件；对嵌套节点按 Enter/Space 或方向键时，祖先节点的展开状态保持不变。

#### Scenario: 嵌套节点按 Enter 只折叠自身

- **WHEN** JSON 树展开 `outer.inner.leaf` 层级且焦点位于 `inner` 节点，用户按下 Enter 或 Space
- **THEN** 仅 `inner` 节点折叠
- **AND** 祖先 `outer` 节点保持展开且其子节点仍可见

#### Scenario: 叶子节点按方向键不影响祖先

- **WHEN** 焦点位于叶子节点，用户按下 ArrowLeft 或 ArrowRight
- **THEN** 所有祖先节点的展开/折叠状态保持不变
