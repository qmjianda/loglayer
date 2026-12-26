# Proposal

## Why

允许根目录校验（`AccessPolicy::path_allowed`）会把 `~` 展开为 home 路径后再判定白名单，但多数 RPC 处理只做了校验、随后仍把未展开的原始路径交给文件系统/工作区状态：

- `OpenFile`：`~/logs/app.log` 通过白名单校验后被 `Session::open` 当作字面量 `~/logs/app.log` 处理，返回 `file not found`；
- `ExportLogs`：`~/exports/out.txt` 通过校验后 `File::create` 尝试在当前目录创建字面量 `~` 目录而失败；
- `SearchWorkspace`：`root="~/logs"` 通过校验后 `Path::new("~/logs").is_dir()` 为 false，返回 `workspace directory does not exist`；
- `PutWorkspaceState/PutWorkspaceFiles/RemoveWorkspaceFile/SaveWorkspaceConfig/GetWorkspaceState/GetWorkspaceFiles/LoadWorkspaceConfig`：`workspace_root_for{,_read}` 直接 `PathBuf::from(fp)`，导致 `.loglayer/workspace.json` 被写到相对路径 `~/...`（当前工作目录下）；
- `Ready`（CLI 位置参数）：启动校验已展开 `~`，`Ready` 却用原始路径打开；
- 两处 `expand_tilde` 实现不一致（`access.rs` 支持 `~\` 且回退 `USERPROFILE`，`main.rs` 只支持 `~/` 且仅读 `HOME`）。

先红：新增 `host::tests::tilde_paths_are_expanded_consistently_across_rpc_commands`，初始 `OpenFile` 返回 `RpcError { code: InvalidInput, message: "file not found: ~/logs/app.log" }`。

## What Changes

- 单一事实源：`access::expand_tilde` 提升为 `pub(crate)` 并在 `main.rs` 重导出；删除 `main.rs` 的重复实现。支持 `~`、`~/`、`~\`，`HOME` 优先、`USERPROFILE` 回退。
- `AppState::workspace_root_for{,_read}` 统一展开 `folder_path`，保证所有工作区文档/状态/历史读写落在展开后的目录。
- `host.rs` 新增 `resolve_allowed_path`/`resolve_allowed_folder`（白名单校验 + 返回展开后路径），并让 `OpenFile`、`ExportLogs`、`SearchWorkspace`、目录/转换检查、工作区命令与 `Ready` 均使用同一展开结果；`ExportLogs`/`SearchWorkspace`/`Ready` 返回的结果路径也同步为展开后路径。
- 新增单元测试 `access::tests::tilde_expansion_handles_root_and_both_separators` 与宿主回归测试 `host::tests::tilde_paths_are_expanded_consistently_across_rpc_commands`（覆盖 ListDirectory/OpenFile/SearchWorkspace/ExportLogs/Put+GetWorkspaceState/Ready）。

## Capabilities

### Modified Capabilities

- `local-access-security`：路径白名单校验与实际文件系统操作必须使用同一 `~` 展开结果，且各 RPC 命令对 `~`/`~\` 行为一致。

## Impact

- 本地宿主：`crates/loglayer-local/src/{access,main,state,host}.rs`
- 协议/前端无变化、不改版本号。
