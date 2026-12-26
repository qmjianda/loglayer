# layer-order-execution Specification

## Purpose
TransformLayer 具备完整管线生命周期；当内置 native 过滤层排在 TRANSFORM 之后时按配置顺序逐行执行（transform 修改内容、native 判定当前文本），其它情况保持 rg 快速路径。

## Requirements

### Requirement: 转换层管线生命周期

`TransformLayer` SHALL 提供 `stage = logic`、`reset()` 与 `filter_line()`（不改可见性返回 True），使转换图层可被 PipelineWorker 正常执行而不报错；`process_line` 继续返回或包装修改后的内容。

#### Scenario: 启用单独转换图层

- **WHEN** 管线包含 ReplaceLayer（TRANSFORM）且无其它过滤层
- **THEN** 管线成功完成，所有原始行可见且替换不改变行数

### Requirement: 处理层按配置顺序执行

内置 native 过滤层（FILTER/LEVEL）SHALL 支持与 ripgrep 开关一致的 Python 判定。当配置顺序中 TRANSFORM 之后出现受支持的 native 过滤层时，PipelineWorker MUST 按图层列表顺序逐行执行 transform 与 native 过滤，使 native 过滤检查当前（可能已转换）文本；TRANSFORM 之前的 native 过滤检查原始文本。其它情况 MUST 保持现有 ripgrep 快速路径不变。

#### Scenario: 转换后过滤

- **WHEN** 顺序为 `[TRANSFORM(SECRET→MASKED), FILTER("MASKED")]`
- **THEN** 含 SECRET 的行经转换后命中 FILTER 并可见，不含 MASKED 的行不可见

#### Scenario: 过滤后转换

- **WHEN** 顺序为 `[FILTER("MASKED"), TRANSFORM(SECRET→MASKED)]`
- **THEN** FILTER 检查原始文本，仅原始含 MASKED 的行可见

#### Scenario: 转换后等级过滤

- **WHEN** 顺序为 `[TRANSFORM(FAIL→ERROR), LEVEL(["ERROR"])]`
- **THEN** FAIL 行转换为 ERROR 后命中 LEVEL 并可见

#### Scenario: 多段交错

- **WHEN** 顺序为 `[TRANSFORM(A→B), FILTER("B"), TRANSFORM(B→C), FILTER("C")]`
- **THEN** 每个过滤层看到其之前所有 transform 后的内容，结果与逐行顺序执行一致

#### Scenario: 常规顺序保持快速路径

- **WHEN** 所有 native 过滤层都在 TRANSFORM 之前（或无 TRANSFORM）
- **THEN** 仍走现有 rg 命令链，不切换有序 Python 路径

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
