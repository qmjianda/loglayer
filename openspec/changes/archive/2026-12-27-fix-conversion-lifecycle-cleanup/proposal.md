# Proposal

## Why

非法日志转换的运行时生命周期存在两处无界/残留问题：

1. `crates/loglayer-local/src/conversion.rs` 的 `ConversionService.operations` HashMap 只增不减：每次 `convert_invalid_log` 插入后永不清理已完成/取消的操作（仅靠 `max_pending=8` 限制同时活跃数），长时间运行内存随转换次数无界增长，陈旧操作 DTO 永久可查。
2. `crates/loglayer-core/src/text_validation.rs` 的 `cleanup_startup_conversions` 只清理 fallback 临时目录（`/tmp/loglayer-<user>/converted`），而正常转换写入源目录 `.loglayer/converted/`；进程崩溃遗留的 `.tmp-*` 与无记录孤立派生文件永远不会被清理，违反文档「启动/生命周期清理 `.tmp-*` 与无记录孤立派生文件」。

先红：`conversion::tests::finished_operations_are_pruned_but_active_and_newest_retained` 初始失败——插入 80 条已完成 + 1 条 queued 操作后再 submit，`operations.len()` 增长到 82（期望裁剪到 ≤64，保留活跃与最新、淘汰最旧）。

## What Changes

- `ConversionService`：已完成/取消操作上限 `MAX_RETAINED_OPERATIONS = 64`；每次 `submit` 后按操作 id 中的序号淘汰最旧的已完成操作，保留所有 `queued/running` 活动操作与最新操作。
- 提取 `cleanup_conversion_dir(dir, max_age)`：清理超龄 `.tmp-*`、超龄且无 `.json` 记录的孤立派生文件、超龄且对应派生文件不存在的孤立记录文件；`resolve_managed_dir`（工作区 `.loglayer/converted`）与 `resolve_conversion_output_dir`（fallback）按 1 小时阈值清理；`cleanup_startup_conversions` 对 fallback 沿用启动全量清理语义（`max_age=0`）。
- 新增操作表裁剪测试与受管目录清理测试（含工作区主目录、过期阈值、活动临时文件保留、成对记录保留）。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：转换操作表有界；受管转换目录的陈旧临时/孤立产物在使用与启动时清理。

## Impact

- 核心/宿主：`crates/loglayer-core/src/text_validation.rs`、`crates/loglayer-local/src/conversion.rs`
- 无协议/前端变化、不改版本号。
