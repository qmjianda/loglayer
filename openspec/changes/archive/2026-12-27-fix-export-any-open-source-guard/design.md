# Design

## 根因

轮 1 修复 `fix-export-log-source-overwrite` 时只在 `export_logs` 内比较 `snapshot.source_path` / `snapshot.source.path`，把“当前导出会话的源文件”当作全集。宿主是多文件单进程，`sessions` 中每个打开会话都持有源文件的只读 mmap；对任一其他会话源文件执行 `File::create` 截断都会让那份 mmap 越过新 EOF（Linux `SIGBUS`）并破坏其内容。

## 修复

- `AppState::any_open_source_matches(&self, target: &Path) -> bool`：短暂持有 sessions 锁克隆 `Arc<Mutex<Session>>` 列表后释放锁，逐个获取会话锁读取 `source_path` 与 `source.path`（gzip 解压派生缓存），调用 `access::paths_refer_to_same_file` 比较真实路径与 Unix `(dev, ino)`。锁顺序避免持 sessions 锁期间做文件系统 I/O 或反向加锁。
- `export_logs` 在 `export_snapshot` 之后、`File::create` 之前调用 `state.any_open_source_matches(&resolved_path)`，并保留对快照两路径的判定以覆盖并发的关闭/替换竞态。
- 判定失败返回既有 `InvalidInput("cannot export over the opened source file")`，不创建/截断输出文件。

## 全仓同类扫描

`.loglayer` 与 `crates/` 中全部写入入口：
- `host.rs::export_logs` 是唯一接收用户可控任意输出路径的写入口 → 已修。
- `state.rs::write_atomic` / `persist_doc` 固定写 `.loglayer/workspace.json`、备份与临时文件，不接收用户任意目标；原子 rename 不截断已映射 inode。
- `compressed::materialize_gzip` 写受管 `.loglayer/decompressed/<hash>` 缓存；`text_validation::convert_log_file_snapshot` 写受管 `.loglayer/converted` 临时/派生文件；均由内部生成路径，不覆盖用户打开的日志。
- `host.rs::cleanup_failed_open`、`conversion.rs` 取消清理仅删除受管派生/记录文件。

## 兼容性

仅新增对“输出路径指向其他已打开会话源文件”的拒绝；其它已存在输出文件覆盖语义不变。无协议/前端变化。
