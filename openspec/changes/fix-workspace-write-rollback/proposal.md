# Proposal

## Why

`AppState::with_workspace` 先在内存 `WorkspaceDoc` 上执行写闭包，再调用 `persist_doc`；当 `.loglayer` 不可写（同名普通文件占用/只读目录/磁盘失败）导致持久化返回 `false` 时，内存文档已被修改且未回滚：

- `put_workspace_state` / `put_workspace_files` / `save_workspace_config` 返回失败，但后续 `get_workspace_state` / `get_workspace_files` 读取到未落盘的脏值；
- 违反映射「写入失败不改变可见状态」与旧 Python 降级模式（store 不可用时读取始终返回默认值），造成 UI 状态与重启后状态不一致。

先红：新增 `state::persistence_tests::failed_workspace_persistence_rolls_back_in_memory_document`；`.loglayer` 被文件占用时写入失败但读取返回 `"L"`（期望 `""`）。

## What Changes

- `with_workspace` 在执行闭包前克隆当前文档快照；若 `persist_doc` 失败则把内存文档恢复为快照并返回 `None`，成功才保留新状态并返回结果。
- 新增回归测试覆盖状态 KV、文件历史与 `save_workspace_config` 写失败后的读取回滚。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：工作区持久化写入失败必须回滚内存文档，读取接口不得暴露未落盘状态。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`
- 协议/前端无变化、不改版本号。
