# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `conversion::tests::finished_operations_are_pruned_but_active_and_newest_retained`；初始失败：80 条已完成 + 1 条 queued 后再 submit，操作数 82（期望 ≤64）。

## 2. 实现

- [x] 2.1 `ConversionService` 增加 `MAX_RETAINED_OPERATIONS=64` 与 `prune_finished_operations`：按 id 序号淘汰最旧非活动操作，保留活跃与最新；`submit` 插入后调用。
- [x] 2.2 核心提取 `cleanup_conversion_dir(dir, max_age)`，清理超龄 `.tmp-*`、孤立派生与孤立记录；`resolve_managed_dir`/`resolve_conversion_output_dir` 按 1 小时阈值调用；`cleanup_startup_conversions` 对 fallback 全量清理。
- [x] 2.3 新增 `managed_conversion_cleanup_removes_stale_temps_and_orphans`（含工作区主目录解析触发清理、阈值与成对文件保留）。

## 3. 验证

- [x] 3.1 新增裁剪/清理测试与既有转换测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
