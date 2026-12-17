# Spec Delta

## ADDED Requirements

### Requirement: 可点击控件指针光标一致性

全局基础样式 SHALL 使未禁用的 `button` 与 `[role="button"]` 使用 `cursor: pointer`，禁用态使用 `cursor: not-allowed`；侧栏导航等可点击按钮在浏览器中的计算样式 MUST 为 pointer。

#### Scenario: 侧栏可点击按钮

- **WHEN** 用户查看侧栏“搜索/工作区/设置”等按钮
- **THEN** 浏览器计算样式 `cursor` 为 `pointer`

#### Scenario: 禁用按钮

- **WHEN** 按钮处于 disabled 或 `aria-disabled="true"`
- **THEN** 计算样式 `cursor` 为 `not-allowed`

#### Scenario: 全局基础规则契约

- **WHEN** 读取 `frontend/src/index.css`
- **THEN** 存在可点击 pointer 与禁用 not-allowed 基础规则，防止新增控件回退
