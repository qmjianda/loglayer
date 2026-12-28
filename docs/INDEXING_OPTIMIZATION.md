# 索引与执行优化

当前实现位于 `crates/loglayer-core`，取代了旧的 Python 全量行偏移数组与 SQLite/ripgrep 管线。

## 源版本与稀疏块行目录（`source.rs`）

- `SourceFile` 持有不可变 mmap 源版本、检测后的编码与约 1MiB 的稀疏检查点目录 `LineIndex`。
- 每个检查点记录字节偏移与累计行数；定位行号 = 检查点二分 + 块内扫描，不为每行保存 8 字节偏移。
- 块按换行模式切分（UTF-8/GBK 等单字节 `\n`，UTF-16 LE/BE 多字节），处理 BOM、CRLF、超长行与无尾换行。
- `LineIndex::extend` 在尾部追加时只扫描旧 EOF 之后的字节，保持与全量重建一致的检查点/行数；`SourceFile::open_incremental` 保留旧编码元数据。
- `chunk_ranges_from(from_line)` 为并行扫描/增量后缀扫描提供带行范围的块切片。

## 并行计划与位图结果（`layers.rs` / `search.rs` / `plan.rs`）

- 条件类型封闭：文本/正则/大小写/全词过滤、级别、行号区间、时间（自定义/自动/Unix/相对）、JSON Lines 字段谓词（点路径、字面点号键、数组下标、equals/contains/regex/exists/gt/lt）。
- 所有条件 AND 组合；每个块在 Rayon 线程池内产出块内稠密位，再按偏移拼装为全局 `LineBitmap`。
- `LineBitmap` 自适应：低密度结果用升序 `Vec<u64>`，密度高于约 1/64 用带 rank 前缀的稠密位图；支持 `and`/`or`/`not`、`rank_lt`、`select`、`prefix`，随机取窗口只需按可见 rank select 物理行。
- `PlanResult` 同时持有 base 可见集、搜索匹配集与最终显示集（过滤模式为交集），追加时可按 `evaluate_from_line` 只扫描后缀并与旧位图合并；`RELATIVE_TIME_FILTER` 等依赖最新时间戳的条件回退全量重算。
- `CancelToken` 在并行块与定期行检查点协作式取消；过期结果不提交。
- 扫描/摘要/搜索通过 `ProgressCallback` 汇报块级完成比例，宿主按 ≥5% 节流后以 `operationStarted` / `operationProgress` 事件推送；并发请求以 `job_seq` 栅栏保证仅最新目标原子提交。

## 版本栅栏与缓存（`loglayer-local`）

- `host.rs` 命令循环在阻塞线程池计算，提交时校验 `job_seq`、session 当前性、源 `generation` 与元数据快照；新同步请求取消旧任务，watch 更新版本后旧查询不发布且自动重试最新版本。
- `watch.rs` 在会话锁外读取元数据/打开新源/计算计划：append 走增量目录+增量计划，同大小改写/截断/inode 替换走重建并提升 `watch_generation`；提交栅栏拒绝迟到任务。
- `cache.rs` 为字节预算 LRU，键包含源版本、编码/大小/行数与计划哈希、引擎版本；淘汰不影响活动会话持有的 `Arc<PlanResult>`。
- `.gz` 解压到工作区 `.loglayer/decompressed/` 受管临时文件（失败回退/清理）。

## 时间摘要与后续优化空间

- `TIME_RANGE_FILTER` 首次查询按块并行构建 min/max/解析计数摘要（`time_index.rs`），按源版本/格式缓存在 `Session.time_summaries`；缓存条目携带源版本，追加仅扩展匹配旧版本条目且旧在途任务写回不覆盖新版本，后续区间查询对摘要证明不可能命中的块直接跳过（约 1MiB 块粒度），缺失时间戳行在 `exclude_outside_range=false` 时保守回退扫描。`unix` 正则解析使用静态 `OnceLock` 复用；快速自动解析覆盖时区偏移（`Z`/`+HH:MM`/`+HHMM`）。
- 导出（任务 2.13）已改为锁外快照 + 约 1024 行窗口流式写入（TXT/JSON/CSV），RPC `export_logs` 峰值内存有界；`export_visible_content` 保留 100,000 行上限返回字符串。
- 已建立类型化 RPC 协议（`loglayer-protocol` + `ts-rs` 生成前端类型）、单写者 `WorkspaceHost` 命令循环与 `/rpc` WebSocket 服务（重连快照、事件 sequence/revision、取消与过期 revision 拒绝）；前端 `bridge_client.ts` 已切换为单一类型化 `rpc/client.ts` 适配，并在订阅/事件流中实时更新 `workspaceProjection` 投影 store（仍待把 hooks 手写请求序号/保存哈希迁移到投影）。
- 渲染段由引擎计算（任务 2.8）与书签内容锚点/内容哈希（任务 3.8/4.6）仍待实现。
- 1.3GB 正式基准脚本与 CI/nightly 分级（任务 5.1/5.2）部分结果记录在 `docs/BENCHMARKS.md`。
