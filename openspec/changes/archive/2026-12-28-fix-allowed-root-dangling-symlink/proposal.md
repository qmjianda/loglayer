# Proposal

## Why

允许根目录白名单要求所有接收文件系统路径的 API 在解析后的真实路径位于白名单内，越界或符号链接逃逸必须返回 403。但 `access::path_allowed` 的规范化在 `canonicalize` 失败时逐级回退到父目录，不会解析「最终分量是悬空符号链接」或「路径后缀中的悬空目录符号链接」：

- 白名单内存在 `escape.txt -> <白名单外>/leaked-export.txt`（目标尚不存在）时，`path_allowed` 判定白名单内路径为允许（旧实现仅按字面前缀比较）；
- `ExportLogs` 随后 `File::create(escape.txt)` 跟随符号链接，在白名单外创建/写入文件，绕过 allowed-root 边界；
- 符号链接环（`canonicalize` 返回 `ELOOP`）也被当成白名单内字面路径放行。

## What Changes

- `crates/loglayer-local/src/access.rs` 新增共享物理路径解析：逐分量展开符号链接（含悬空链接、最终分量链接、相对/根相对目标与链接环深度上限），再对已存在最长前缀 `canonicalize` 并拼回缺失后缀；白名单根目录规范化与 `path_allowed` 判定统一复用该解析。
- 链接环或无法解析的路径按越界拒绝（fail-closed）。
- 先红后绿回归：`access::tests::allowed_roots_reject_dangling_symlink_escapes`（悬空文件/目录链接逃逸、白名单内悬空链接、链接环）与宿主端到端 `host::tests::export_logs_rejects_dangling_symlink_escape_outside_allowed_root`（旧实现导出成功并在白名单外创建文件，修复后返回 403 且不创建目标）。

## Capabilities

### Modified Capabilities

- `local-access-security`：允许根目录白名单的路径解析必须展开悬空与最终分量符号链接，链接环 fail-closed。

## Impact

- 宿主：`crates/loglayer-local/src/access.rs`（共享路径解析 + 单测）、`crates/loglayer-local/src/host.rs`（端到端回归）
- 无协议/前端/版本/依赖/UI 变化
