# Proposal

## Why

Rust 宿主把「是否走无锁读路径」的分类函数 `command_is_read_only`（`host.rs`）同时复用作只读模式门禁（`rpc.rs`）：

- 该路由分类把 `GetSnapshot`/`Ready`/`CliOpenPaths`/`OpenWorkspace`/`OpenFile`/`CloseFile`/`SetFileEncoding`/`ApplyView`/`SetDecorations`/`Search`/`CheckFileWatch` 归入 actor 路径，只读模式因此把这些读取/计算/会话内命令全部 403 拒绝——`--read-only` 下前端连快照/ready 都拿不到，无法打开、搜索、过滤或跟随日志（旧 Python `_READ_ONLY_BLOCKED` 仅拦截显式写入端点）。
- 反向漏掉了真正的写命令 `ExportLogs`：只读模式下 `export_logs` 可向白名单内任意路径写文件，违反 `openspec/specs/local-access-security/spec.md`「只读模式拒绝导出到文件」「导出输出路径」。
- 现有 `rpc::tests::ws_token_and_read_only_access_control` 还把「只读拒绝 OpenFile」当预期固化。

先红：`cargo test -p loglayer-local read_only` 三条新断言失败——`GetSnapshot` 被只读门禁拒绝（Unauthorized）、`ExportLogs` 未被阻断、`OpenFile` 在只读下被拒。

## What Changes

- 拆分两个概念：`command_is_read_only` 保留为「免 actor 直读路径」路由分类并加注释；新增独立安全门禁 `command_blocked_in_read_only` 只匹配显式写入命令（`ExportLogs`、`ConvertInvalidLog`/`CancelInvalidLogConversion`、工作区状态/文件/删除/保存配置、书签写操作、缓存配置/清理、并发配置）。
- `rpc.rs` 只读模式校验改用 `command_blocked_in_read_only`。
- 测试：宿主单测覆盖阻断集合与放行集合（快照/Ready/打开/关闭/切换编码/视图/搜索/跟随/级别统计/导出可见内容/检查/转换查询）；RPC 集成测试只读下 `GetSnapshot`/`OpenFile`/`Search` 成功、`ExportLogs` 返回 Unauthorized 且不产生输出文件、书签写入被拒；修正旧的只读拒绝 OpenFile 断言。

## Capabilities

### Modified Capabilities

- `local-access-security`：只读模式按显式写入命令集合独立门禁，不得与执行路由分类混用；读取/计算/会话内命令保持可用。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`、`crates/loglayer-local/src/rpc.rs`
- 无协议/前端变化、不改版本号。
