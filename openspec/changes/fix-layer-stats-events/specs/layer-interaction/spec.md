# Spec Delta

## ADDED Requirements

### Requirement: 宿主图层统计事件驱动计数徽章与 Overview Ruler 分布

在视图/搜索/装饰层/编码/监视刷新提交后，宿主 MUST 异步计算并向订阅客户端发布 `statsFinished` 事件：`stats` 以图层 id 为键，为启用且带查询/等级条件的图层及非空搜索（键 `search`）给出匹配 `count` 与 20 桶归一化分布 `distribution`。FILTER/LEVEL 统计 MUST 同时满足其前置 FILTER/LEVEL 父条件且自身作为后续统计的父条件；渲染层（HIGHLIGHT/ROWTINT）统计同样受前置过滤约束但不约束后续图层。禁用或缺失 id 的图层 MUST NOT 出现；匹配 MUST 基于源编码解码后的文本与既有整词/大小写/正则语义。统计任务 MUST 带序列栅栏：会话已被新视图/关闭/替换时过期结果 MUST NOT 发布。前端客户端 MUST 将事件转换为既有 `statsFinished(fileId, statsJson)` 信号，使现有图层计数徽章与 Overview Ruler 获得真实数据。

#### Scenario: 图层计数包含前置过滤与搜索

- **WHEN** 5 行日志依次为 `ERROR Database Timeout`、`ERROR Database`、`INFO Database`、`ERROR Timeout`、`ERROR Other`，应用 FILTER(`ERROR`)、HIGHLIGHT(`Database`) 并搜索 `Database`
- **THEN** 发布统计中 `l1.count=4`、`l2.count=2`、`search.count=3`
- **AND** 各分布长度为 20，命中的桶按最大桶归一化为 1.0，未命中桶为 0

#### Scenario: 禁用图层不统计且不同编码按解码文本匹配

- **WHEN** FILTER 图层被禁用或 GBK 日志用整词模式匹配 `ERROR`
- **THEN** 禁用图层不出现在统计键中
- **AND** UTF-8/GBK 等源按解码后的字符判断整词边界并正确计数

#### Scenario: 装饰层同步刷新统计

- **WHEN** 应用视图后通过 `SetDecorations` 仅保留新的 HIGHLIGHT(`Timeout`)
- **THEN** 新 `statsFinished` 不再包含已移除图层
- **AND** 当前搜索与保留查询图层的计数正确

#### Scenario: 前端事件桥接

- **WHEN** WebSocket 收到 `statsFinished` 事件 `{fileId, stats}`
- **THEN** `fileBridge.statsFinished` 信号以文件 id 与 `JSON.stringify(stats)` 负载触发
