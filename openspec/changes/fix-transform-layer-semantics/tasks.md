# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layers::tests::transforms_before_filters_use_transformed_content_in_order`；初始失败：`[TRANSFORM(SECRET→MASKED), FILTER(MASKED)]` 可见 `[2]`（期望 `[0,2]`）。
- [x] 1.2 新增 `layers::tests::transform_content_respects_switches_and_capture_references`；初始失败：`regex`/`caseSensitive`/`wholeWord` 读取错误键、Python `\g<1>` 引用与非法引用回退不生效。

## 2. 实现

- [x] 2.1 新增 `CompiledTransform`（标准配置键 + 预编译正则）与 `OrderedStep`/`ordered_line_visible`/`compute_ordered_visible_bitmap`；仅当有效 TRANSFORM 位于条件之前时走有序路径，其余保持并行位图快路径。
- [x] 2.2 `transform_content` 复用 `CompiledTransform`。
- [x] 2.3 新增 `parse_replacement_parts`/`normalize_replacement`：统一 `$1/${1}/$0/$$` 与 `\1/\g<1>/\\`，校验捕获组存在，非法配置 no-op。

## 3. 验证

- [x] 3.1 新层序/替换测试与既有图层/渲染/导出测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
