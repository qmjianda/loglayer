# Spec Delta

## ADDED Requirements

### Requirement: TRANSFORM 与其后过滤层按配置顺序逐行执行

当图层列表中存在启用的 TRANSFORM/REPLACE（或内置脱敏变换）位于某个可见性条件（FILTER/LEVEL/JSON_FIELD/时间等）之前时，基础可见性 MUST 按图层顺序逐行执行：每遇到变换先对当前行文本应用该变换，后续条件检查变换后的文本；变换之前的条件检查原始文本；多个变换与过滤交错时逐段累积生效。没有任何条件时全部行保持可见；所有条件都在变换之前（或无有效变换）时维持原并行位图快速路径；非法/空变换 no-op，不影响后续条件。

#### Scenario: 转换后过滤

- **WHEN** 图层顺序为 `[TRANSFORM(SECRET→MASKED), FILTER(MASKED)]`，输入 `SECRET alpha` / `other` / `MASKED already`
- **THEN** 可见行为 `[0, 2]`（原始 SECRET 行经转换命中 FILTER）

#### Scenario: 过滤后转换

- **WHEN** 图层顺序为 `[FILTER(MASKED), TRANSFORM(SECRET→MASKED)]`
- **THEN** FILTER 只看原始文本，仅原始含 MASKED 的行可见

#### Scenario: 多段交错

- **WHEN** 图层顺序为 `[TRANSFORM(A→B), FILTER(B), TRANSFORM(B→C), FILTER(C)]`，输入 `A one` / `B two` / `C three`
- **THEN** 可见行为 `[0, 1]`，与逐行顺序执行一致

#### Scenario: 转换后等级过滤

- **WHEN** 图层顺序为 `[TRANSFORM(FAIL→ERROR), LEVEL([ERROR])]`
- **THEN** `FAIL x` 行转换后命中 LEVEL 可见，`INFO y` 不可见
