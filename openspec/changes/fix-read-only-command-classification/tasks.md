# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主单测（阻断/放行集合）与 RPC 集成测试 `ws_read_only_allows_read_compute_and_blocks_file_export`；初始失败：`GetSnapshot` 在只读下返回 Unauthorized、`ExportLogs` 未阻断、只读拒绝 `OpenFile`。

## 2. 实现

- [x] 2.1 `host.rs` 新增独立只读门禁 `command_blocked_in_read_only`（仅显式写入命令：ExportLogs、转换/取消、工作区写、书签写、缓存配置/清理、并发配置）；保留 `command_is_read_only` 作为免 actor 直读路由并注明不可用于安全门禁。
- [x] 2.2 `rpc.rs` 只读校验改用 `command_blocked_in_read_only`。
- [x] 2.3 更新旧 `ws_token_and_read_only_access_control` 断言（只读拒绝 ExportLogs 而非 OpenFile）；宿主测试覆盖阻断与放行清单。

## 3. 验证

- [x] 3.1 `cargo test -p loglayer-local read_only` 全绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
