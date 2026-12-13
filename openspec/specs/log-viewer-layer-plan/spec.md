# log-viewer-layer-plan Specification

## Purpose
TBD - created by archiving change log-viewer-layer-plan. Update Purpose after archive.

## Requirements

### Requirement: 图层计划每帧只构建一次

`LogViewer` SHALL 在 `layers` 引用变化时用 `useMemo` 构建一次 `LayerPlan`，并下传给所有可见行；`LogRow` MUST 直接消费计划，不得逐行重建图层 Map、过滤有效图层或序列化配置。

#### Scenario: 多行共享同一计划

- **WHEN** `LogViewer` 渲染 N 行且 `layers` 引用不变
- **THEN** `buildLayerPlan` MUST 只调用一次
- **AND** 所有 `LogRow` 使用同一 `LayerPlan` 对象

#### Scenario: 禁用与文件夹级联

- **WHEN** 图层自身禁用或任一祖先文件夹禁用
- **THEN** 该图层 MUST NOT 出现在计划的 `types/configs` 中
- **AND** 系统托管图层同样排除

#### Scenario: 空图层

- **WHEN** `layers` 为空或全部禁用
- **THEN** 返回稳定的空计划
- **AND** `LogRow` 不调用渲染器

### Requirement: 配置签名与匹配正则复用

`LayerPlan` SHALL 预计算配置签名供渲染缓存使用；相同 query/配置的匹配正则 MUST 复用同一编译结果，避免逐行重复编译。

#### Scenario: 预计算签名

- **WHEN** `renderLayers` 收到计划签名
- **THEN** MUST 使用该签名生成缓存 key
- **AND** MUST NOT 再次对 configs 调用 `JSON.stringify`

#### Scenario: 正则复用

- **WHEN** 两行使用相同 query、regex、caseSensitive、wholeWord
- **THEN** `buildMatcher` MUST 返回同一 `RegExp` 实例

#### Scenario: 配置变化

- **WHEN** query 或匹配开关变化
- **THEN** `buildMatcher` MUST 返回不同实例
- **AND** 渲染结果不得串用旧配置
