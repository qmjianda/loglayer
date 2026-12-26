# Spec Delta

## ADDED Requirements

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
