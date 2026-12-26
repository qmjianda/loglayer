# Spec Delta

## ADDED Requirements

### Requirement: 空白字符显示展开后高亮段与显示文本对齐

当用户开启 `showWhitespace` 且日志行包含 tab（`\t`）时，系统 SHALL 将原始内容坐标的高亮段（搜索高亮、图层/引擎渲染段）映射到空白展开后的显示坐标，使高亮背景精确覆盖匹配文字；MUST NOT 因 tab 展开多出的显示字符产生偏移、截断或将高亮落到非匹配文本上。关闭 `showWhitespace` 或不含 tab 的行 MUST 保持原偏移行为。

#### Scenario: 搜索高亮在 tab 展开后精确覆盖匹配词

- **WHEN** 行为 `a\tb ERROR`，开启 `showWhitespace`，搜索高亮词为 `ERROR`
- **THEN** 展开后的显示文本为 `a→ b·ERROR`
- **AND** 高亮 `<mark>` 的文本恰为 `ERROR`，其前导文本为 `a→ b·`

#### Scenario: 引擎渲染段在多个 tab 展开后精确覆盖目标文本

- **WHEN** 行为 `\tX\tbold`，引擎渲染段为原始偏移 `[3, 7)`（覆盖 `bold`），开启 `showWhitespace`
- **THEN** 展开后的显示文本为 `→ X→ bold`
- **AND** 高亮 span 的文本恰为 `bold`
