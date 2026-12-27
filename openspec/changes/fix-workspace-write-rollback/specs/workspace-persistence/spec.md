# Spec Delta

## ADDED Requirements

### Requirement: 工作区写入失败回滚内存文档

当 `.loglayer/` 不可写或 `workspace.json` 原子写失败导致持久化返回失败时，`put_workspace_state`/`put_workspace_files`/`remove_workspace_file`/`save_workspace_config` MUST 返回失败且将缓存的 `WorkspaceDoc` 回滚到本次调用前状态；后续 `get_workspace_state`/`get_workspace_files`/`load_workspace_config` MUST 继续返回回滚后的旧值或默认值，不得暴露未落盘的修改。持久化成功时保持原有写入、备份轮换与并发串行化语义。

#### Scenario: 不可写工作区写入失败后读取保持默认

- **WHEN** `.loglayer` 被普通文件占用，先后调用 `put_workspace_state("layout","L")`、`put_workspace_files([a.log])`、`save_workspace_config({files:[a.log],activeFilePath:"a.log"})`
- **THEN** 三个写调用均返回失败
- **AND** `get_workspace_state("layout")` 为空、`get_workspace_files()` 为空、`load_workspace_config()` 为空字符串
