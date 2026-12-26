# Spec Delta

## ADDED Requirements

### Requirement: Overview Ruler 不遮挡原生滚动条并支持全量拖动定位

Overview Ruler SHALL 定位在原生垂直滚动条左侧（按容器实测 `offsetWidth - clientWidth` 偏移），不得覆盖原生滚动条；ruler 自身 SHALL 响应指针按下/拖动并按全量滚动范围映射滚动位置（配合超大面积压缩缩放），同时转发滚轮滚动事件。ruler 保持为滚动容器兄弟覆盖层，MUST NOT 改变 `scrollHeight`。

#### Scenario: ruler 让出原生滚动条宽度

- **WHEN** 日志容器实测存在 10px 原生垂直滚动条
- **THEN** ruler 的右偏移为 10px，不与原生滚动条重叠
- **AND** ruler 不处于 `pointer-events: none` 的不可交互状态

#### Scenario: 拖动 ruler 覆盖全量行范围

- **WHEN** 用户或测试在 ruler 顶部按下并拖到底部（含 30M px 缩放的大文件）
- **THEN** 滚动容器 `scrollTop` 覆盖从 0 到 `maxPhysicalScroll` 的全量范围
- **AND** 大文件可定位到末尾行而非只移动数百行

#### Scenario: ruler 上滚轮仍可滚动

- **WHEN** 指针位于 ruler 上滚动滚轮
- **THEN** 日志容器按逻辑行距滚动（大文件按缩放比反算物理滚动量）
- **AND** 滚轮事件不因 ruler 覆盖层而丢失
