# Design

- **根因**：受管缓存/回退目录共用「直接 `create_dir_all` + 写入」模式，缺少符号链接/所有权/权限统一防线；可预测临时路径与未校验的 `.loglayer` 允许越界写入或读取。
- **共享防线**：`loglayer_core::managed_dir` 提供 `ensure_safe_subdir` / `ensure_managed_dir` / `validate_managed_dir` / `managed_temp_subdir` / `sanitize_scope_component`：
  - 逐级 `symlink_metadata` 校验：符号链接或非目录一律拒绝，不创建其后代；
  - 缺失目录用 `create_dir`（不 `create_dir_all`）逐级创建，Unix 以 `0700` 模式创建；
  - 私有模式校验：对既有目录尝试收紧到 `0700` 并复核无组/其他权限位（旧版本同属主目录可平滑收紧；他属主目录收紧失败即拒绝）；
  - 可写探测：在目录内以 `create_new` 创建并删除唯一探针文件，确认当前用户拥有写权限；
  - 用户作用域片段净化：拒绝 `/`、`\`、`..`、空值，限长 32，环境变量注入不会产生路径穿越。
- **各入口接入**：
  - 转换：`resolve_managed_dir` 走 `ensure_managed_dir(canonical_source, [".loglayer","converted"])`，不再在符号链接目标内预创建目录；回退 `managed_temp_subdir(temp_root, "converted")`；`cleanup_startup_conversions` 仅校验通过后清理。
  - gzip：工作区 `.loglayer/decompressed` 走 `ensure_managed_dir`；目录含符号链接/普通文件占位/不可写时回退 `managed_temp_subdir(temp_root, "decompressed")`；保留失败清理新建空目录与 `Io` 回退语义。
  - 工作区持久化：`write_atomic` 走 `ensure_managed_dir(root, [".loglayer"])`；`load_doc`/`persist_doc` 读取前走无写校验，符号链接 `.loglayer` 返回空文档且写入失败回滚（既有 `with_workspace` 回滚逻辑）。
- **兼容性**：旧版本已创建的私有/同属主 `0755` 目录会被收紧后继续复用；工作区 `.loglayer` 正常目录行为不变；回退 gzip 目录从共享 `/tmp/loglayer-decompressed` 变为按用户隔离 `/tmp/loglayer-<scope>/decompressed`（规范仅要求系统临时目录回退）。
- **验证**：核心 `managed_dir` 单测 + 转换/gzip 先红回归 + 宿主工作区持久化先红回归；全量 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`；不引入依赖。
