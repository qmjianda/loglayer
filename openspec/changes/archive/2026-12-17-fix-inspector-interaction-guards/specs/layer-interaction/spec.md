# Spec Delta

## ADDED Requirements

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
