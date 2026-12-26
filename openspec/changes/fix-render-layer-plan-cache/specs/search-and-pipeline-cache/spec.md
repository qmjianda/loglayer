# Spec Delta

## ADDED Requirements

### Requirement: 计划缓存键排除纯渲染层

计划缓存标识 MUST 仅纳入影响可见性/搜索匹配的图层；纯渲染显示层（`HIGHLIGHT`、`ROWTINT`、`JSON_FIELD_HIGHLIGHT`、`JSON_STRUCTURED`、`BOOKMARK`、`FOLDER`）的增删或配置变化 MUST NOT 改变计划缓存键，MUST 复用已有计划结果；同时 `CommitPlan` MUST 以最新图层配置更新渲染层，使新样式立即生效。同时影响可见性的 `LEVEL` 等过滤图层配置变化 MUST 继续使计划键不同。未知图层类型继续保守纳入键以避免错误复用。

#### Scenario: 仅修改渲染层配置命中计划缓存

- **WHEN** 同一源版本与过滤层下修改 HIGHLIGHT 查询/颜色并增加 ROWTINT 后再次 `ApplyView`
- **THEN** 诊断 `cacheStats.pipeline` 的 `computed` 不增加且 `memory_hit` 增加 1
- **AND** 后续读取的可见行段包含新高亮颜色 token、行样式包含新 rowtint token

#### Scenario: 过滤层配置变化仍使计划键不同

- **WHEN** `LEVEL` 配置从 `["ERROR"]` 变为 `["WARN"]`
- **THEN** 规范化图层计划键不同，计划须重新计算
