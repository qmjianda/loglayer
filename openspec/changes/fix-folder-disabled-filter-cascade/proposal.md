# Proposal

## Why

`render.rs::parse_render_layers` 已按祖先 `groupId` 递归计算有效启用并排除系统托管层，但核心过滤/转换的 `layers.rs::parse_layers` 只读取单层 `enabled`，忽略 `groupId`/`isSystemManaged`：

- 脏数据/旧持久化/直接 RPC 传入“外层文件夹 enabled=false，内层/孙层 enabled=true”时，孙层 FILTER/TRANSFORM/LEVEL 等仍参与 `compute_plan` 与 watch 刷新重算，违反 `layer-interaction`「嵌套文件夹启停递归级联：后端构建处理层实例与触发统计、watch 重算时 MUST 仅使用祖先链路全部启用的图层」；
- 循环 groupId（a→b→a）也未按无效处理；`isSystemManaged` 标记的处理层未被排除，与渲染层及旧实现不一致。
- 先红：新增核心测试 `disabled_ancestor_folder_and_system_managed_layers_do_not_filter`：祖先文件夹禁用时孙层 FILTER 仍返回 `Some([0, 2])`（期望 `None` 全可见）。

## What Changes

- `parse_layers` 读取 `groupId`/`isSystemManaged`，按与渲染层一致的递归规则计算有效启用（自身启用且祖先链全部启用、无环、非系统托管；父节点缺失按自身启用），并将结果写入 `LayerSpec.enabled`。
- 所有下游（计划过滤/转换/时间摘要/缓存键/监视刷新）自动只使用有效启用图层；保持图层顺序与非法 JSON 校验/错误语义。
- 新增宿主测试 `disabled_ancestor_folder_filter_excluded_from_plan_and_watch`：脏文件夹配置下首次 ApplyView 与 append 后 `CheckFileWatch` 均不应用子层过滤。

## Capabilities

### Modified Capabilities

- `layer-interaction`：后端处理管线（计划、转换、watch 重算）与渲染层统一按祖先链路有效启用并排除系统托管层。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`
- 宿主：`crates/loglayer-local/src/host.rs`（测试）
- 协议/前端无变化、不改版本号。
