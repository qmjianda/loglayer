# frontend-error-containment Specification (Delta)

## ADDED Requirements

### Requirement: 应用外壳渲染错误隔离

系统 SHALL 在整个 React 应用根部提供错误边界：任一后代组件在渲染或 effect 中抛出未捕获异常时，显示错误恢复界面（含错误信息与重试按钮），不得让整个页面变为空白；日志视图内部的独立错误边界保持不变。

#### Scenario: 根组件子树异常不黑屏

- **WHEN** 应用根部边界下的任一组件渲染时抛出异常
- **THEN** 页面显示“渲染错误”界面与错误消息
- **AND** 提供“重试”按钮用于重置边界
- **AND** 不出现整页空白
