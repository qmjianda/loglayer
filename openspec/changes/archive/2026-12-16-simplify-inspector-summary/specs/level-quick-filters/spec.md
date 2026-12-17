# Spec Delta

## REMOVED Requirements

### Requirement: 级别统计可点击过滤

**Reason**: 文件摘要中的级别统计与图层系统/FilterBar 重复，点击会隐式创建或改写固定 id 的内部图层，且触发全文件 rg 统计扫描。

**Migration**: 按级别过滤通过“添加图层 → 等级过滤（LEVEL）”创建显式图层；FilterBar 统一展示与移除过滤图层，历史 `quick-level-filter` 图层仍可正常显示和移除。
