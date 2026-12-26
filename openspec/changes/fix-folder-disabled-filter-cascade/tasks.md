# Tasks

## 1. 复现（红）

- [x] 1.1 新增核心测试 `disabled_ancestor_folder_and_system_managed_layers_do_not_filter`；初始失败：祖先禁用时孙层仍过滤出 `[0, 2]`（期望 `None`）。

## 2. 实现

- [x] 2.1 `parse_layers` 解析 `groupId`/`isSystemManaged`，递归计算有效启用（深度 <=64 防环、父缺失按自身、系统托管排除）并写回 `LayerSpec.enabled`。
- [x] 2.2 新增宿主测试验证脏文件夹配置下 ApplyView 与 watch append 重算均排除子层。

## 3. 验证

- [x] 3.1 核心与宿主目标测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
