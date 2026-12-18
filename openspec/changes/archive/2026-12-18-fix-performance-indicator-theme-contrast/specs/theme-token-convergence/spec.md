# Spec Delta

## ADDED Requirements

### Requirement: 调试性能指示器与书签行 hover 使用语义主题 token

调试模式下的性能指示器 SHALL 使用语义主题 token 呈现容器背景、边框、分隔与数值颜色，MUST NOT 使用硬编码白色透明度类（如 `bg-white/*`、`text-white/*`、`border-white/*`），确保在明暗主题的日志背景上均可读；涉及正常/低 FPS、正常/高内存的状态颜色 MUST 使用语义成功/危险色。书签列表行 hover 背景 SHALL 使用主题 hover 变量而非硬编码白色透明度。

#### Scenario: 浅色主题下调试性能指示器可读

- **WHEN** 用户在浅色主题启用调试模式并查看日志视图右下角性能指示器
- **THEN** 指示器容器使用主题 elevated 背景与 subtle 边框，数值文本使用主题 secondary 文本色
- **AND** 容器与数值不包含任何 `*-white/*` 硬编码类
- **AND** FPS、内存 MB、缓存计数仍正确展示

#### Scenario: 低帧率/高内存状态保持语义危险色

- **WHEN** 指标 `isLowFps` 或 `isHighMemory` 为 true
- **THEN** 对应数值使用 `text-theme-danger`，正常状态使用主题成功/次要文本色

#### Scenario: 书签行 hover 在明暗主题均有反馈

- **WHEN** 用户在浅色或深色主题 hover 书签列表行
- **THEN** 行背景使用主题 hover 色，而非不可见的白色半透明叠加
