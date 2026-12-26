# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layers::tests::json_field_config_normalizes_field_and_numeric_values`；初始失败：字段路径 `" level "` 过滤返回空集（期望 `[0]`）。

## 2. 实现

- [x] 2.1 `JSON_FIELD` 配置编译对 `field` 做 `trim()`，纯空白视为未激活。
- [x] 2.2 数值 `equals` 对输入执行 `trim().parse::<f64>()`，与高亮/gt/lt 一致。

## 3. 验证

- [x] 3.1 新测试（带空白字段、纯空白字段、带空白数值 equals 与高亮对照）转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
