# Proposal

## Why

源基线栅栏（`ensure_source_baseline_for_read`）已覆盖热路径行读取、视图计划、书签读写与文件快照，但只返回坐标/rank 的查询与折叠显示导航命令（`GetSearchMatchIndex`、`GetSearchMatchPhysical`、`GetNearestSearchRank`、`GetNearestSearchRankAtPhysical`、`GetSearchMatchesRange`、`PhysicalToVisualIndex`、`VisualToPhysicalIndex`、`RevealPhysicalLine`、`SetHiddenRunExpanded`、`CollapseAllHiddenRuns`）尚未接入。文件在同 inode 上被外部改写/替换且监视尚未刷新时，这些命令会继续基于旧快照返回旧匹配坐标、旧可视/物理行映射或接受基于旧显示布局的折叠操作，与内容读取返回 `stale` 的语义不一致；在未启用监视或刷新延迟期间会让前端导航/定位落到旧坐标。

## What Changes

- 上述 10 个派生坐标/rank 与折叠显示命令统一接入共享 `ensure_source_baseline_for_read` 源基线栅栏：
  - 源陈旧（外部替换/截断/同大小原地改写）时返回带 `fileId` 与 `reason=file_view_unavailable` 的 `stale` 错误，不返回旧坐标、不修改旧显示布局。
  - 同身份安全追加（旧前缀未改写）仍继续基于旧快照服务；`CheckFileWatch` 刷新提交新源版本后恢复并返回新坐标。
  - 元数据未变时仅执行既有 O(1) stat 基线检查，不引入额外采样。
- 新增宿主回归测试覆盖 10 个命令刷新前 stale 与刷新后恢复，并扩展现有安全追加回归断言 rank/范围命令仍可服务旧快照。
- 无协议/前端/依赖/版本号变更；`bridge_client` 已有错误降级语义（返回 -1/空），前端无需修改。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：新增「索引/坐标与折叠显示命令共享源基线栅栏」Requirement。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`
- 测试：`crates/loglayer-local/src/host.rs` `#[cfg(test)]`
- 无协议生成、前端、README/HelpPanel、版本号或依赖变化。
