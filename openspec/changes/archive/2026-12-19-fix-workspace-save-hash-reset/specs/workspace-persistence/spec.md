# Spec Delta

## ADDED Requirements

### Requirement: 切换工作区重置会话保存哈希

工作区切换时，会话保存去重基线（`lastSavedHashRef`）SHALL 立即重置；恢复新工作区配置成功后再记录新工作区哈希。MUST NOT 沿用上一工作区的哈希抑制新工作区保存，即使两个工作区打开的会话内容哈希相同（如父子工作区共享同一文件路径）。

#### Scenario: 跨工作区相同内容仍保存

- **WHEN** 工作区 A 恢复会话（文件路径与 activeFilePath 为 H），切换到空工作区 B 后用户打开同一文件使会话哈希仍为 H，并调用 `saveConfig()`
- **THEN** 必须调用 `saveWorkspaceConfig(B 的配置路径, 配置)`
- **AND** 不因沿用 A 的已保存哈希跳过保存

#### Scenario: 恢复成功后不重复保存

- **WHEN** 切换到有保存会话的工作区 C 并成功恢复
- **THEN** 去重基线更新为 C 恢复后的哈希
- **AND** 内容未变化时后续自动保存不重复写盘
