# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layers::tests::missing_layer_config_keys_use_schema_defaults`；初始失败：TIME_RANGE 缺省 pattern/format 返回 `None`（期望可见 `[1,2]`）。

## 2. 实现

- [x] 2.1 增加默认常量并在 LEVEL `levels` 缺失时使用全部等级（显式空数组仍隐藏全部）。
- [x] 2.2 TIME_RANGE `pattern`/`format` 缺失时使用 registry 默认值（显式空串仍 no-op）。

## 3. 验证

- [x] 3.1 新测试（TIME_RANGE 缺省、LEVEL 缺省、LEVEL 显式空）转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
