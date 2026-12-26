# Spec Delta

## ADDED Requirements

### Requirement: 纵向滚动定位由自绘滚动条提供且不被 Overview Ruler 遮挡

（重写分支落地替代原「概述标尺覆盖原生滚动条并拖动」方案：原生纵向滚动条替换为自绘 `VirtualScrollbar`，Overview Ruler 只渲染标记列且不参与滚动位置指示；全量定位由自绘滚动条完成。）

日志视图 SHALL 使用右侧独立列的自绘纵向滚动条（最小滑块 44px，支持拖动与轨道点击全量定位）；Overview Ruler SHALL 仅在存在图层分布/书签标记时渲染并位于滚动条左侧独立列，不得与滚动条重叠或拦截滚动定位；滚动容器保持原生滚轮/键盘/横向滚动，且滚动条/Ruler MUST NOT 改变 `scrollHeight`。

#### Scenario: 自绘滚动条全量拖动定位

- **WHEN** 用户打开 30M px 缩放高度的大文件并拖动自绘滚动条滑块到底部
- **THEN** 滚动容器 `scrollTop` 覆盖 0 到 `maxPhysicalScroll` 全量范围，最后一行完整可见
- **AND** 滑块最小高度至少 44px

#### Scenario: Ruler 与滚动条分列不重叠

- **WHEN** 当前视图存在图层分布或书签标记
- **THEN** Overview Ruler 位于滚动条左侧独立列，两者矩形不相交
- **AND** 无标记时不渲染空 Ruler 列

#### Scenario: 滚轮与横向滚动保持可用

- **WHEN** 用户滚轮滚动或在 Ruler/滚动条区域操作日志
- **THEN** 滚轮按逻辑行距滚动（大文件按缩放比反算物理滚动量），横向滚动保持原生可用
