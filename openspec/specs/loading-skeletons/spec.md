# loading-skeletons Specification

## Purpose
定义核心等待场景的骨架屏与进度反馈能力：文件索引构建时展示进度环（挂载已实现的 IndexingOverlay）、搜索结果加载中展示行级骨架占位、统计拉取中展示骨架条，消除纯文字加载态与"数据跳变"，提升大文件场景的等待体验。

## Requirements

### Requirement: 索引构建进度环

系统 SHALL 在文件索引构建期间展示进度环（圆形 SVG 进度 + 百分比 + 状态文字，即 IndexingOverlay），替代纯文字加载提示；索引完成（fileLoaded）后进度环消失并展示日志内容。

#### Scenario: 索引中显示进度环

- **WHEN** 文件正在构建索引（indexingFileIds 包含该文件）
- **THEN** 面板区域展示圆形进度环 + 百分比 + "正在构建索引" 状态文字
- **AND** 展示的不是纯文字行（进度环组件已挂载生效）

#### Scenario: 索引完成隐藏进度环

- **WHEN** 索引构建完成（fileLoaded 信号到达）
- **THEN** 进度环消失
- **AND** 日志内容正常渲染

### Requirement: 搜索结果行级骨架

系统 SHALL 在搜索结果加载中展示行级骨架占位（animate-pulse，复用 FileLoadingSkeleton 的设计语言）；结果到达后骨架替换为真实结果行。

#### Scenario: 搜索中显示骨架占位

- **WHEN** 搜索结果加载中（isLoading 为真）
- **THEN** 结果列表区域展示若干行级骨架占位（脉冲动画），而非仅纯文字 "加载中..."

#### Scenario: 结果到达替换骨架

- **WHEN** 搜索结果返回
- **THEN** 骨架占位被真实结果行替换
- **AND** 不残留骨架元素

### Requirement: 核心等待态使用统一主文案

系统 SHALL 在文件打开/索引期间使用“文件加载中”作为主状态文字，在图层流水线处理期间使用“图层处理中”作为主状态文字，在搜索期间使用“搜索中”作为主状态文字；状态栏、覆盖层和日志视图 SHALL 使用同一组文案来源。

#### Scenario: 文件加载和索引中显示统一文案

- **WHEN** 文件正在打开或构建索引
- **THEN** 文件加载相关状态表面显示“文件加载中”
- **AND** 已有百分比和文件名上下文仍然显示

#### Scenario: 图层流水线中显示统一文案

- **WHEN** FILTER、TRANSFORM 或其他图层流水线操作正在进行
- **THEN** 状态栏显示“图层处理中”
- **AND** 已有进度信息仍然显示

#### Scenario: 搜索中显示统一文案

- **WHEN** 搜索操作正在进行
- **THEN** 状态栏和日志视图的等待提示显示“搜索中”
- **AND** 搜索结果数量及现有加载视觉效果保持不变

#### Scenario: 搜索悬浮窗搜索中不显示无结果

- **WHEN** 搜索请求进行中（per-tab isSearching 为真）且结果尚未返回
- **THEN** 查找悬浮窗计数区显示“搜索中”而非“无结果”
- **AND** 计数区与输入框不进入错误态样式

#### Scenario: 错误信息优先

- **WHEN** 当前操作返回错误
- **THEN** 继续显示现有错误信息
- **AND** 错误信息不被统一等待文案覆盖

#### Scenario: 操作完成后清除等待文案

- **WHEN** 文件加载、图层处理或搜索完成
- **THEN** 对应等待文案消失
- **AND** 日志内容、结果或“就绪”状态正常显示

### Requirement: 索引进度不被提前管线信号清除

文件索引尚未完成期间，后端 MUST NOT 因图层或搜索同步发出零行数的 `pipelineFinished` 或 `operationStatusChanged("ready")`；此类同步请求 SHALL 延迟到索引完成并先发出 `fileLoaded` 之后执行。前端在文件仍处于索引进度态时 SHALL 忽略提前到达的 `pipelineFinished`，不得清零已记录行数、隐藏进度条/索引覆盖层或清除索引进度状态。

#### Scenario: 索引中空图层同步不结束进度

- **WHEN** 文件正在建立索引，前端防抖后以空图层/空搜索调用 `sync_all`
- **THEN** 后端在索引完成前不发出 `pipelineFinished` 与 `ready` 状态
- **AND** 索引完成后先发出含正确总行数的 `fileLoaded`，再发出管线完成信号

#### Scenario: 索引中配置图层延迟应用

- **WHEN** 文件正在建立索引，用户配置过滤图层或搜索
- **THEN** 配置被记录并延迟到索引完成后应用
- **AND** 最终可见行按过滤/搜索结果计算，行数不出现先归零再恢复

#### Scenario: 前端忽略索引期间的提前管线信号

- **WHEN** 文件处于索引进度态（`indexingFileIds` 包含该文件）时收到 `pipelineFinished`
- **THEN** 不把该文件行数写成零，不清除索引进度与处理状态
- **AND** 索引完成后正常展示日志内容

### Requirement: 文件打开发出索引进度事件并在失败时清理

宿主 `OpenFile` 在通过参数与访问白名单校验后 MUST 立即发出 `operationStarted(fileId, "indexing")`；校验/索引过程中 MUST 通过 `operationProgress(fileId, "indexing", percent)` 以单调不减且节流（每次至少 5%）的百分比上报进度，并在索引完成后到达 100%，再发出 `FileLoaded`。打开失败、取消或过期提交 MUST 发出 `operationError(fileId, "indexing", error)`，使前端能清除索引进度态并展示错误。进度回调 MUST NOT 改变校验/编码/索引结果。

#### Scenario: 成功打开发送进度并到达 100

- **WHEN** 客户端调用 `OpenFile` 打开合法日志文件
- **THEN** 事件流包含位于 `FileLoaded` 之前的 `operationStarted(indexing)` 与 `operationProgress(indexing)`
- **AND** 进度百分比单调不减且最终为 100

#### Scenario: 打开失败清理索引态

- **WHEN** 客户端调用 `OpenFile` 打开不存在的文件
- **THEN** 事件流先包含 `operationStarted(indexing)`，随后包含 `operationError(indexing)`（带 `fileId` 上下文）
- **AND** 不发出 `FileLoaded`，不建立会话
