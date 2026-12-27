# Spec Delta

## ADDED Requirements

### Requirement: 整词正则匹配必须支持同起点替代分支回退

正则 + 整词模式下，若正则引擎在起始位置选中的左优先分支因后/前词边界不满足（前后为 Unicode 字母数字或 `_`）而无效，系统 MUST 尝试同一位置其它可行替代分支（例如 `foo|foobar` 在文本 `foobar` 必须匹配 `foobar`），不得因 `find_iter` 已推进而漏匹配；搜索、FILTER、HIGHLIGHT/ROWTINT 渲染与 TRANSFORM 替换 MUST 使用一致的整词边界语义（匹配前后非词字符或行首尾）。整词 + 正则可以保留捕获组引用并正确替换。

#### Scenario: 搜索/FILTER 匹配更长替代分支

- **WHEN** 以 `regex=true, wholeWord=true, caseSensitive=true` 匹配 `foo|foobar`
- **THEN** 文本 `foobar` 与 `foo` 匹配，`foobarbaz` 不匹配
- **AND** CJK 模式 `错误|错误码` 匹配 `错误码` 但不匹配 `错误码表`

#### Scenario: HIGHLIGHT 渲染覆盖更长分支

- **WHEN** HIGHLIGHT 图层配置 `query="foo|foobar", regex=true, wholeWord=true` 渲染行 `foobar`
- **THEN** 产生且仅产生覆盖 `0..6` 的高亮段

#### Scenario: TRANSFORM 替换更长分支与捕获组

- **WHEN** TRANSFORM 配置 `find="foo|foobar", replace="X", regex=true, wholeWord=true` 作用于 `foobar`
- **THEN** 替换结果为 `X`
- **AND** `find="id=(\d+)", replace="uid=$1", regex=true, wholeWord=true` 对 `id=42 ok` 仍替换为 `uid=42 ok`
