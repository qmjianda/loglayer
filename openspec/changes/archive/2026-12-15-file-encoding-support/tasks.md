# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_encoding.py`：断言 BOM 优先（UTF-8/UTF-16 LE/BE）、无 BOM UTF-16 启发式、UTF-8 快速路径、GBK/GB18030/Big5/Shift_JIS/EUC-KR 检测与别名归一化、非法编码拒绝。
- [x] 1.2 新增 `tests/unit/test_file_encoding.py`：打开 UTF-8 BOM/GBK/GB18030/UTF-16 LE/UTF-16 BE/无 BOM UTF-16 日志，断言 `fileLoaded` 载荷含编码/标签/来源，首行无 BOM，中文行内容与行数正确。
- [x] 1.3 同文件覆盖统一路径：中文搜索、过滤管线、级别统计、时间范围预过滤、导出、搜索结果页/行预览在 GBK/UTF-16 与 UTF-8 同内容文件上结果一致。
- [x] 1.4 同文件覆盖切换编码与缓存：`set_file_encoding` 切换后内容/搜索刷新、`auto` 恢复检测、非法编码失败且不变、偏移缓存与过滤/搜索缓存不跨编码复用。
- [x] 1.5 覆盖文件监视：GBK/UTF-16 追加行按编码切分与解码；自动模式替换为另一个编码会重检编码；手动覆盖时替换沿用覆盖编码。
- [x] 1.6 更新 `tests/unit/test_vfs.py`：provider 元数据编码与 GBK/UTF-16 读取解码正确。
- [x] 1.7 更新前端测试：`StatusBar.test.tsx` 编码控件真实可选、自动检测标签、切换回调与失败提示；`useFileManagement.test.tsx` 合并编码字段；新增文档契约断言 README/HelpPanel 不再声称仅支持 UTF-8。
- [x] 1.8 运行新增/更新测试，确认失败（红）。

## 2. 编码模块与依赖

- [x] 2.1 `pyproject.toml` 增加 `chardet>=5.2,<6`，`constraints.txt` 更新 `chardet==5.2.0`，`tests/unit/test_python_constraints.py` 的 DIRECT 加入 `chardet`。
- [x] 2.2 新增 `backend/loglayer/encoding.py`：编码注册表/别名归一化/检测顺序/解码/行偏移扫描/ripgrep 映射，测试 1.1 转绿。
- [x] 2.3 编写 `rg_command` 编码参数测试并更新 `build_command`/`base_args` 生成 `--encoding`（位于模式之前）。
- [x] 2.4 新增 `scan_line_offsets` 单测覆盖单字节与 UTF-16 行分隔符及 BOM 偏移。

## 3. 会话与读取路径

- [x] 3.1 `LogSession` 增加编码/来源/覆盖状态；`LogSession` 默认 UTF-8 兼容现有测试。
- [x] 3.2 `FileBridge.open_file` 支持可选 `encoding` 与自动检测；`fileLoaded` 三个发射点统一包含编码字段；`IndexingWorker` 用编码感知行偏移。
- [x] 3.3 `LineContentView`、`LineReader`、`VFS LocalFileProvider` 统一按会话编码解码；`LineReader` 暴露 `byte_searchable`；更新 `vfs.py` 删除未接线 chardet 原型。
- [x] 3.4 `time_index._read_key` 对非 ASCII 兼容字节搜索（UTF-16）回退解码行正则；补 UTF-16 时间过滤测试。
- [x] 3.5 导出与预览测试通过（复用统一解码）。

## 4. 搜索/过滤/统计贯通

- [x] 4.1 `compute_search_matches`、`PipelineWorker`、`StatsWorker` 接收编码并通过 `--encoding` 传给 rg；StatsWorker 子进程输出显式按 UTF-8 解码。
- [x] 4.2 `FileBridge` 的 pipeline、fast-append、search、stats 调用点传入会话编码；`StatsWorker`/`scan_log_level_stats`/`LevelStatsService` 缓存键与增量合并区分编码。
- [x] 4.3 刷新/编码测试全部转绿；确认 UTF-8 默认路径参数快照无回归。

## 5. 缓存与编码切换

- [x] 5.1 `metadata_cache` 为 `file_index_cache` 增加 `encoding` 列（兼容旧库迁移），`CachedFileIndex`/`get_offsets`/`put`/内存热缓存键区分编码；补迁移与隔离测试。
- [x] 5.2 `cache_keys` 的图层/搜索 hash 对非 UTF-8 纳入编码，默认 UTF-8 哈希不变；补单测。
- [x] 5.3 实现 `FileBridge.set_file_encoding(file_id, encoding)`：校验、自动重检、重建 offsets、清派生缓存与 stats、重启管线并发出带编码的 `fileLoaded`；无效编码返回 False。
- [x] 5.4 CLI 新增 `POST /api/set_file_encoding`，`open_file` 透传可选 `encoding`；补 API/桥接测试。

## 6. 文件监视编码贯通

- [x] 6.1 `file_watch.scan_append` 支持 `line_break` 两字节分隔符与跨块边界；`build_watch_candidate` 支持编码与自动重检并返回候选编码。
- [x] 6.2 `_refresh_watched_file` 使用候选编码做 append/重写分析、`scan_append`、stats 增量合并与 session 更新；手动覆盖时沿用覆盖编码；替换编码变化时清缓存/重索引。
- [x] 6.3 watch 编码测试全部转绿。

## 7. 前端状态栏与文档

- [x] 7.1 前端类型/桥接：`FileLoadedInfo`/`FileData` 增加编码字段，`mergeFileLoaded` 保留更新；新增 `setFileEncoding` API 与 `FileBridgeAPI` 方法。
- [x] 7.2 `StatusBar` 编码控件：真实 `select`（自动检测/编码选项），展示当前检测或手动编码，切换回调与禁用/失败处理；`App.tsx` 接入切换与失败 toast。
- [x] 7.3 更新 `HelpPanel.tsx`、中英文 `README.md` 编码说明与文档契约测试；更新 `StatusBar.test.tsx`/`useFileManagement.test.tsx`。
- [x] 7.4 运行 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check` 转绿。

## 8. 验证

- [x] 8.1 `python3 -m pytest tests/unit/test_encoding.py tests/unit/test_file_encoding.py tests/unit/test_vfs.py tests/unit/test_rg_command.py tests/unit/test_file_watch.py -q` 全绿。
- [x] 8.2 `python3 -m pytest -q` 全绿。
- [x] 8.3 `ruff check backend tests` 通过。
- [x] 8.4 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全绿。
- [x] 8.5 如涉及 e2e 结构调整，运行相关 e2e/light 套件通过。
- [x] 8.6 `openspec-cn validate file-encoding-support --strict` 通过。

## Workflow follow-up

- 在项目审查要求满足后归档该变更，更新主规范并验证归档结果。
- 推送分支/PR 后观察 CI/E2E workflow 全绿，再考虑版本发布。
