# export-visible-view

## ADDED Requirements

### Requirement: 实时监视模式导出

系统 SHALL 在实时监视（watch reader）模式下仍能读取可见行内容并完成导出，不得依赖已关闭的 mmap。

#### Scenario: 监视中导出

- **WHEN** 文件处于实时监视状态，用户导出当前可见视图
- **THEN** 导出成功并包含当前可见行
- **AND** 三种格式均可生成内容
