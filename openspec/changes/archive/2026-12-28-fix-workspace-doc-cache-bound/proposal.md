# Proposal

## Why

- 宿主 `AppState.workspaces` 以任意工作区根路径为键长期缓存 `WorkspaceDoc`，`with_workspace` 与只读 `read_workspace_doc` 两个入口都会无条件插入且从不淘汰；长驻宿主被持续访问不同目录时，内存随访问过的工作区根数量线性增长，违反商用级常驻内存有界要求。
- 同一宿主中 `sessions`/`plan_cache`/`stage_timings`/`conversions`/`time_summaries` 等状态均已有显式清理或上限，工作区文档缓存是唯一无界增长映射。

## What Changes

- `crates/loglayer-local/src/state.rs` 新增有界 LRU `WorkspaceCache`（上限 `MAX_CACHED_WORKSPACES = 32` 个最近使用的工作区根）：读写两条入口统一经 `get_or_load` 加载/命中并刷新最近使用顺序，超限时淘汰最久未使用的根；被淘汰根下次访问从 `.loglayer/workspace.json` 重新加载，持久化状态与写失败回滚语义不变。
- 新增两条先红后绿宿主回归测试：写入与只读加载分别超过上限时缓存保持有界、LRU 淘汰顺序正确、淘汰后从磁盘恢复且重启读取一致。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：新增「工作区文档内存缓存有界 LRU」Requirement（4 场景）。

## Impact

- 仅 `crates/loglayer-local/src/state.rs` 与对应测试、OpenSpec 规范；RPC 协议、前端、README/HelpPanel、版本号与依赖无变化。
