# Proposal

## Why

`AppState::get_workspace_state` / `get_workspace_files` / `load_workspace_config` 是只读 RPC（`get_workspace_state`、`get_workspace_files`、`load_workspace_config`，只读模式下也允许），但实现走 `with_workspace`：

- `with_workspace` 无论是否修改都会调用 `persist_doc` → `write_atomic(workspace.json)`，并把上一版轮换写入 `workspace.bak.json`；读一次状态就产生磁盘写/备份轮换；
- folder 为空时也会 `create_dir_all(.loglayer)`，缺失工作区被读接口凭空创建；
- `with_workspace` 还通过 `workspace_root_for` 修改全局 `workspace_dir` 当前上下文，读接口带 `folder_path` 会静默切换当前工作区；
- 违反 `local-access-security` 只读模式「读取端点不产生持久化副作用」与 `workspace-persistence` 单写者/显式写盘语义。

先红：`state::persistence_tests::workspace_read_apis_do_not_create_or_rewrite_persistence` 初始失败——`get_workspace_state("missing", Some(root))` 后 `.loglayer/workspace.json` 被创建，且 `current_workspace_dir()` 被切换。

## What Changes

- 新增只读根解析 `workspace_root_for_read`（按 `folder_path` 定位但不修改当前 `workspace_dir`）。
- `get_workspace_state` / `get_workspace_files` / `load_workspace_config` 改用 `read_workspace_doc`（健康文档读取不写盘/不轮换备份，缺失文档不创建目录），保留损坏/旧 schema 文档的隔离/迁移恢复写回语义；写接口继续走 `with_workspace`/`persist_doc`。
- 无可用备份的不可恢复文档（如未来 schema）在隔离后写回清洗空文档（与既有 `with_workspace` 读后恢复行为一致）。
- 测试覆盖：读取缺失工作区不创建 `.loglayer`、不切换当前上下文；已有文档读取后文件字节不变且不生成备份文件；state/files/config 三个读接口均不写盘。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：工作区读取接口必须无写盘副作用、不得切换当前工作区上下文。
- `local-access-security`：只读模式下读取类工作区端点不产生持久化副作用。

## Impact

- 宿主：`crates/loglayer-local/src/state.rs`
- 协议/前端无变化、不改版本号。
