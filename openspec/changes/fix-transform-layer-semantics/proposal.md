# Proposal

## Why

原生 Rust 的 TRANSFORM/REPLACE 图层丢失了既有语义（`layer-order-execution`、`replace-layer-filtering`）：

1. **图层顺序被忽略**：`compute_base_visible_bitmap_observed` 仅把各过滤层编译为对原始行 AND 求值，TRANSFORM 完全不参与过滤；`[TRANSFORM(SECRET→MASKED), FILTER(MASKED)]` 看不到转换后的 SECRET 行，`[FILTER, TRANSFORM]` 与 `[TRANSFORM, FILTER]` 无区别，TRANSFORM 后的 LEVEL 也不检查转换文本。旧 Python 流水线在 TRANSFORM 后出现 native 过滤层时按图层顺序逐行 transform→过滤，前序过滤仍看原始文本。
2. **搜索开关配置键不匹配**：前端 DynamicForm 对 search 字段写 `regex`/`caseSensitive`/`wholeWord`（`layerValidation.ts` 也校验这些键），Rust 却读取 `find_regex`/`find_caseSensitive`/`find_wholeWord`，导致前端配置的正则、区分大小写、整词开关全部无效（例如 `regex=true` 的 `find="id=(\\d+)"` 被当字面量）。
3. **替换引用语法不全**：Rust 直接把替换串交给 `regex::replace_all`，不支持既有规格/旧实现的 Python `\\1`/`\\g<1>` 写法；引用不存在的捕获组时 `regex` 会替换为空串，而旧行为是原样返回不替换（安全回退）。

先红：`layers::tests::transforms_before_filters_use_transformed_content_in_order` 初始失败（`[TRANSFORM, FILTER]` 可见 `[2]`，期望 `[0,2]`）；`transform_content_respects_switches_and_capture_references` 覆盖开关与 `$1/${2}/$0/$$/\\g<1>`、非法正则/无效引用回退（初始同样失败：配置键与 Python 引用不生效）。

## What Changes

- 新增 `CompiledTransform`（预编译一次正则）与 `OrderedStep`：遍历图层时按顺序记录 Transform 与 Condition；存在「有效 TRANSFORM 位于任意过滤条件之前」时走 `compute_ordered_visible_bitmap` 按行顺序应用变换并求值条件（并行分块、取消/进度保持）；否则维持原有 AND 条件快速位图路径（无 transform 或 transform 都在过滤之后）。
- `CompiledTransform::compile` 改读标准配置键 `regex`/`caseSensitive`/`wholeWord`；`transform_content` 改为复用 `CompiledTransform`，保证可见性判定与展示/导出变换一致。
- 替换串解析器 `parse_replacement_parts`/`normalize_replacement`：支持 `$1`/`${1}`/`$0`/`$$` 与 Python `\\1`/`\\g<1>`/`\\\\`，统一转换为 Rust `${n}` 语法并转义字面 `$`；捕获组不存在/正则非法/空 find 时该变换 no-op（原样返回不替换）。
- 新增层序测试（转换后过滤/过滤后转换/多段交错/转换后 LEVEL）与替换开关/引用测试。

## Capabilities

### Modified Capabilities

- `layer-order-execution`：TRANSFORM 与其后的过滤层必须按配置顺序逐行执行（前置过滤看原始文本、后置过滤看转换后文本）。
- `replace-layer-filtering`：严格遵循前端 `regex`/`caseSensitive`/`wholeWord` 开关、捕获引用（含 Python 写法）与非法配置安全回退。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`
- 协议/前端无变化、不改版本号。
