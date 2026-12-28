## ADDED Requirements

### Requirement: 文件元数据快照校验源基线且陈旧时不跨版本解析书签锚点

`GetFileInfo` MUST 与热路径读取/视图/书签操作共享同一源基线栅栏：若会话源已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致）且尚未由监视刷新提交新版本，`GetFileInfo` MUST 返回可静默丢弃的 `stale` 错误（`reason=file_view_unavailable`），不得返回按旧索引映射新字节构造的不一致快照。`GetSnapshot` 与 `workspace_snapshot` 等快照构造入口在源陈旧时 MUST NOT 调用 `resolve_anchor` 将持久化书签按新版本字节重定位；MUST 保留旧版本行号与旧行数，将已有锚点标记为悬空（`dangling=true`）且不改写持久化锚点，待 `CheckFileWatch` 刷新提交新版本后再按新内容解析。同一身份纯追加且旧前缀未改写时 MAY 继续服务旧快照。陈旧判定在元数据未变化时仅允许 O(1) 元数据检查，不得读取全文件。

#### Scenario: 陈旧源上 GetFileInfo 返回 stale

- **WHEN** 已打开日志在同 inode 上被外部改写/截断为不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `get_file_info` 返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 不返回陈旧行数与新字节混合的书签快照
- **AND** `CheckFileWatch` 刷新提交后 `get_file_info` 恢复并返回新行数与新版本元数据

#### Scenario: 陈旧快照不跨版本重定位书签

- **WHEN** 文件书签位于第 0 行，磁盘源被同 inode 改写为新内容且书签引文在新字节中位于其他行，尚未刷新
- **THEN** `GetSnapshot`/`workspace_snapshot` 中该文件书签 `line_index` 保持旧行号 0、锚点 `dangling=true`
- **AND** 快照的 `line_count` 保持旧版本行数，不混入新版本行数或新字节偏移
- **AND** 监视刷新提交后快照/`GetFileInfo` 按新内容解析书签并更新行号

#### Scenario: 安全追加仍可读取文件信息

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行且旧前缀字节未改写，尚未触发监视刷新
- **THEN** `get_file_info` 成功返回旧快照行数与书签行号
- **AND** 刷新提交后返回包含新行的新版本快照
