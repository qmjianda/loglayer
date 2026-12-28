# Design

- **根因**：会话以不可变 `Arc<SourceFile>`/行索引/计划服务热路径读取，但 `SourceFile` 的 mmap 指向磁盘同一 inode。外部原地改写/截断后，mmap 字节变化而旧索引/匹配仍按旧偏移工作，产生混合内容甚至越界风险；外部替换后路径指向新文件而旧快照仍被当作当前视图返回。`CheckFileWatch` 的刷新栅栏只在轮询时生效，读取窗口内缺少基线校验。
- **轻量防线（性能论证）**：
  - 常驻热读新增开销 = 一次 `fs::metadata`（`watch::read_meta`）+ 5 个整数比较，O(1) 系统调用，不读取/不哈希任何文件内容；相对 `ReadDisplayRows`/`ReadVisibleLines` 已有窗口解码/格式化/渲染开销可忽略。
  - 仅当磁盘元数据与会话基线（size/mtime/ctime/dev/ino）不同时才进入差异分类；同身份且大小增长时调用既有共享 `SourceFile::prefix_matches_fingerprint`（有界 ≤512KiB 采样 SHA-256），结果按精确 `WatchMeta` 缓存到 `Session::verified_append_meta`；元数据再次变化才重新校验。刷新提交/编码提交后清空缓存。
  - 元数据不变（绝大多数热读）不触碰 mmap 字节以外的磁盘内容或哈希逻辑，保持原有 O(窗口) 读取预算。
- **判定语义**：
  - `Current`：元数据与基线完全一致、压缩派生源（受管解压副本不可变）、或基线未知/路径暂时不可访问（旧 mmap 是稳定最后版本，状态由 `CheckFileWatch` 的 `unavailable` 表达）。
  - `SafeAppend`：同一文件身份（dev/ino，Windows creation_time）且大小增长，旧前缀采样指纹仍与快照一致——旧视图仍是新文件的一致前缀，允许读取旧版本（不混入新字节），刷新提交后再切换新版本。
  - `Stale`：身份变化（替换）、大小缩小（截断）、同大小改写、或同身份增长但旧前缀指纹不一致（原地重写）——旧索引与磁盘字节不再一致，拒绝读取。
- **错误分类**：`Stale`（`RpcError::stale("source snapshot changed")` + `context.reason = file_view_unavailable`）。前端 `RpcClient` 将 `stale` 归为可静默丢弃的过期视图，`LogViewer` 既有重试/对账会在 `CheckFileWatch` 刷新提交后恢复新内容，无需新增协议字段；导出仍沿用 `unavailable/file_view_unavailable`。
- **入口统一**：`host.rs::ensure_source_baseline_for_read` 接入 `ReadVisibleLines`、`ReadDisplayRows`、`GetLinesByIndices`、`GetSearchResultsPage`、`GetLogLevelStats`（含缓存命中与扫描后校验）。`ExportVisibleContent`/`ExportLogs` 已有 `ExportSourceBaseline` 前后校验不重复改动。
- **未修候选（写入/派生计算路径）**：`ApplyView`/`Search` 计划计算与书签锚点解析/写入在外部改写窗口内仍直接使用会话源快照，属下一批同源加固候选（低概率窗口，需与栅栏/锚点语义一并设计）。
- **验证**：先红测试证明旧实现返回混合/陈旧内容；修复后先红转绿；全部随 `cargo test --workspace` 与 CI 常规门禁执行。
