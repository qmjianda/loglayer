# Design

## Context

参见 `proposal.md - Why`。当前 `FileBridge.open_file` 直接对 `resolve_file_path(file_path)` 建立 `LocalFileProvider.open_session_mapping`（mmap），后续索引、行读取、搜索/过滤管线、级别统计与搜索都读取该路径或 `session.mmap`；`session.path` 同时被用于展示与书签键。`get_directory_contents` 列出所有条目，但 `get_log_files_recursive` 仅按 `.log/.txt/.json/.csv/.md` 或裸名过滤；前端文件夹上传也按扩展名过滤。

## Goals / Non-Goals

**Goals:**
- 最小侵入地让 `.gz` 复用完整分析管线：解压到稳定缓存文件后让 `session.path` 指向可 mmap 的解压文件。
- 保留原始 `.gz` 路径用于展示、工作区历史、导出文件名与书签键，保证书签跨重开可用。
- 源文件变化时缓存失效；损坏 gzip 优雅失败；实时监视明确降级。
- 保持未压缩文件行为、性能与既有测试不变。

**Non-Goals:**
- 不支持 `.zip`/`.zst`/`.bz2` 或嵌套压缩归档。
- 不支持压缩文件实时追加/尾部监视（gzip 追加流式重写成本高，明确降级为 `unavailable`）。
- 不做解压大小上限、磁盘配额或后台预热；解压为打开时的同步步骤。
- 不改变备份/宿主机原文件，解压缓存仅位于工作区 `.loglayer/decompressed/`（或临时目录）。

## Decisions

1. **解压到可 mmap 的缓存文件（而非新增流式解压 provider）**
   - 现有索引/管线/搜索统计都依赖文件路径（rg 进程）或 mmap，缓存文件可零改动复用全部能力且 rg 原生支持大文件。
   - 备选：新增 gzip 专用 provider/流式读取——需重写索引、rg 管道与随机访问，复杂且易出错；纯内存解压——大 `.gz` 会耗尽内存，放弃。
   - 新增 `backend/loglayer/compressed.py`：
     - `is_gzip_path(path)`：后缀 `.gz` 大小写不敏感。
     - `materialize_gzip(source_path, workspace_dir)`：计算源快照键 `sha256(realpath|mtime_ns|size)`，目标 `<cache_dir>/<source_id>-<snapshot>.log`（`source_id = sha256(realpath)[:16]` 便于清理同一源旧缓存）；目标已存在直接复用；否则 `gzip.open` 流式复制到同目录临时文件后 `os.replace` 原子落盘，成功后清理同 `source_id` 的旧缓存（保留目标）。工作区缓存目录不可写（`OSError`）时回退 `tempfile.gettempdir()/loglayer-decompressed`。损坏 gzip 抛异常由调用方转为返回 `False`。
   - 缓存复用安全性：键包含源真实路径、`st_mtime_ns` 与 `st_size`；同键视作同一压缩内容快照。

2. **`LogSession` 区分读取路径与源路径**
   - `LogSession(path)` 新增可选 `source_path`（默认等于 `path`），新增属性 `compressed`（`source_path != path`）或显式 `source_path` 比较；`session.path` 始终为实际读取/mmap/rg 路径（`.gz` 为解压缓存），`session.source_path` 为原始路径。
   - `open_file`：解析 `source_path` → 确认工作区/缓存已就绪 → 若 `.gz` 调 `materialize_gzip` 得到 `read_path`（异常/非法 gzip 打印并返回 `False`，不创建 session）→ `LogSession(file_id, read_path, provider, source_path=source_path)` → 后续索引/cache lookup 全部使用 `read_path`（`_cache.get_offsets(read_path, ...)`、缓存写回、管线/搜索/统计、缓存失效保持一致）。
   - 展示与持久化改用 `session.source_path`：
     - `fileLoaded` 的 `path`/`name`（open_file 缓存命中/空文件分支、`_on_indexing_finished`、`set_file_encoding`）；
     - `restore_bookmarks` / `_persist_bookmarks`（`search_mixin.py`）与 `_invalidate_bookmarks_for_replaced_file` 的 KV key；
     - `get_file_info` 返回源路径与源文件 stat（`lineCount` 仍取会话行数）；
     - 导出器文件名（`export_logs`、`export_visible_content` 的 `LogExporter(file_id, session.source_path)`）。
   - 其余内部缓存键（行偏移缓存、处理/搜索缓存、级别统计缓存）继续使用 `session.path`（解压快照缓存路径），天然按快照隔离且保持在会话期间一致。

3. **监视降级**
   - `check_file_watch(file_id)` 在检查会话有效后，若 `session.compressed` 立即返回 `{**session.watch_status, "state": "unavailable"}`；不提交 `_refresh_watched_file`，不创建 `watch_reader`。前端既有 `useFileWatch` 接收该状态后在 LogViewer 展示“暂无法更新 · 保留上次结果”，轮询只读内存状态，无副作用。
   - `_refresh_watched_file` 等现有路径不会被压缩会话触发；`_invalidate_bookmarks_for_replaced_file` 同步改用 `source_path` 保证键一致。

4. **文件发现**
   - `get_log_files_recursive` 扩展名集合加入 `.gz`（`file.lower().endswith(...)`）。
   - 前端 `useFileManagement.ts` 文件夹上传过滤加入 `.gz`（统一小写比较以防大写扩展名；保持原有 `.log/.txt/.json` 与无扩展名兼容）；`App.tsx` 文件输入 `accept` 增加 `, .gz`。
   - 远程路径选择器/文件树本就列出所有文件，无需改动。

5. **测试策略（ATDD 先红后绿）**
   - 单元 `tests/unit/test_compressed.py`：`is_gzip_path`；`materialize_gzip` 解压内容/缓存位置/复用同一文件/源变化后生成新缓存并清理旧缓存/损坏 gzip 抛错/目录递归收录 `.gz`。
   - 集成 `tests/integration/test_gzip_log_support.py`：打开 `.gz` 等待 indexing，断言 `fileLoaded` 源路径/名称/行数/解压大小、读取行内容、GBK 解码、JSON 元数据、搜索与级别统计、书签跨重开、`check_file_watch` 返回 unavailable 且不建任务、损坏文件打开失败、普通文件监视回归。
   - 前端相关测试：运行 `npm test` 与 `tsc`/`lint` 保证过滤调整无回归；可在现有 `useFileManagement` 测试中补充上传过滤断言（如有现成测试入口则加一条，否则以静态实现与全量测试验证）。

## Risks / Trade-offs

- [解压大 `.gz` 占用磁盘/时间] → 流式解压、缓存复用与旧快照清理；本变更不做上限，README 提示首次打开需解压；失败/损坏不留半成品（临时文件+原子替换）。
- [漏改某个 `session.path` 导致展示成缓存路径或书签键漂移] → 逐项审查所有 `session.path` 使用点（emission、书签 KV、导出、`file_info`、watch）；用集成测试断言 `fileLoaded`/`file_info`/书签恢复均基于原始 `.gz` 路径。
- [源文件在解压期间变化产生半旧缓存] → 快照键取解压前 stat；解压完成后源变化最多导致一次后续重新打开生成新键（不污染原文件）；不做额外校验以保持简单。
- [只读模式/白名单与 gzip 交互] → 白名单校验发生在 `open_file` 入口针对原始 `.gz` 源路径；缓存写入工作区 `.loglayer` 与既有缓存目录同级，只读模式语义不变（内部缓存仍维护）。
- [Windows 上 gzip 打开占用/句柄问题] → 使用 `gzip.open` 上下文完整关闭后再 `os.replace`；清理旧缓存失败仅忽略，不影响打开。

## Migration Plan

1. 先写单元与集成验收测试并运行确认失败（红）。
2. 新增 `compressed.py` 与 `LogSession.source_path`，调整 `open_file`、展示/书签/导出/`file_info`、`check_file_watch`、文件发现过滤。
3. 更新 README 中英说明，运行全部后端/前端测试、ruff、tsc、lint、format、build。
4. 回滚：移除 `compressed.py` 并恢复 `file_bridge.py`/`session.py`/`utils.py` 路径使用即可；解压缓存位于 `.loglayer/decompressed/` 可安全删除，无数据迁移。
