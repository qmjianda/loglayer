# log-viewer-decomposition Specification

## Purpose
TBD - created by archiving change log-viewer-decomposition. Update Purpose after archive.

## Requirements

### Requirement: 滚动位置记忆有界且可独立测试

滚动位置 SHALL 由独立模块按 `scrollKey` 记录，MUST 保持有界 LRU（上限 256），重复写入同一 key MUST 刷新最近使用顺序。

#### Scenario: 读写

- **WHEN** 记录某 key 的 scrollTop 后读取
- **THEN** 返回最近记录值

#### Scenario: 超限淘汰

- **WHEN** 记录超过 256 个 key
- **THEN** 最久未使用的 key MUST 被淘汰
- **AND** 最近写入的 key 仍可读取

### Requirement: 缩放几何与渲染窗口为纯函数

`totalLines * lineHeight` 超过 30,000,000 px 时 SHALL 压缩物理滚动高度，并按比例映射逻辑 scrollTop；渲染窗口 SHALL 由可见行数与至少 50 行缓冲推导，边界不得越界。

#### Scenario: 普通文件

- **WHEN** 总高度未超过上限
- **THEN** 物理与逻辑 scrollTop 一致
- **AND** 窗口大小不超过总行数

#### Scenario: 超大文件缩放

- **WHEN** 总高度超过 30M px
- **THEN** `useScaling` 为 true
- **AND** 逻辑 scrollTop 按物理/逻辑最大滚动比例映射

#### Scenario: 顶部与底部窗口

- **WHEN** 位于首行或末行
- **THEN** `desiredWindowStart` MUST 夹取在 `[0, maxWindowStart]`

### Requirement: 浮层从主组件拆出且行为不变

右键菜单、书签评论与 JSON 展开 SHALL 由 `LogViewerOverlays` 渲染；菜单项、portal 定位、键盘导航与回调语义 MUST 与拆分前一致。

#### Scenario: 右键菜单操作

- **WHEN** 用户点击“复制整行”/“切换书签”/“以此过滤”
- **THEN** 对应回调 MUST 触发
- **AND** 菜单 MUST 关闭

#### Scenario: JSON 展开

- **WHEN** 菜单触发“展开 JSON”
- **THEN** JSON 浮层显示对应行内容
- **AND** 关闭按钮 MUST 隐藏浮层
