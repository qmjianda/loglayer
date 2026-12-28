# Design

- **根因**：受管目录安全只校验目录组件（`managed_dir::ensure_safe_subdir`），但目录内文件使用可预测名称且走 `File::create`/`fs::read_to_string`/`is_file()` 等跟随符号链接的标准库 API；不可信工作区可提交叶节点链接，把写入重定向到宿主外部文件或把读取指向外部文件。
- **共享防线**：`managed_dir::read_managed_text` 用 `symlink_metadata` 要求真实普通文件；`managed_dir::write_managed_file_atomic` 用进程内计数器 + PID 生成唯一隐藏临时文件名并 `create_new(true)`（`O_EXCL` 语义）打开，避免预置临时链接；目标若为符号链接先 `remove_file` 移除链接本身（不跟随），再 `rename` 原子替换。目标为目录等非普通文件明确失败。
- **接入入口**：`state.rs::write_atomic`（`workspace.json`/`workspace.bak.json`/`workspace.corrupt.json`）、`load_doc`/`persist_doc` 读取；`compressed.rs::prepare_in_dir` 仅复用 `symlink_metadata().file_type().is_file()` 的缓存条目，预置链接/占位仅删除链接后重新解压；`text_validation.rs::converted_metadata_for` 记录文件同规则校验。
- **不改变**：`.loglayer` 目录级校验/私有权限、正常缓存复用与原子写命名语义（不再产生旧的 `workspace.tmp` 固定名）、损坏隔离/备份恢复语义、转换临时文件（`create_new` + 随机 token）与用户导出路径校验。
- **扫描结论**：运行时写入入口仅工作区持久化、gzip 解压缓存、转换输出（随机 token + `create_new`）、受管目录可写探测（`create_new`）、用户导出（已有 allowed-root 真实路径 + 覆盖保护）；运行时派生读取入口仅工作区文档、gzip 缓存、转换记录（本轮已统一）。
- **验证**：旧实现 4 条先红测试（共享防线新增契约、工作区预置 `workspace.tmp` 覆盖外部文件/主文档与备份链接外泄、gzip 缓存符号链接返回外部文件、转换记录符号链接元数据泄漏）→ 修复后全绿；补宿主端到端 `open_gzip_replaces_preplanted_symlink_cache_entry`。
