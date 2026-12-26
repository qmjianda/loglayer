# Design

## Context

- `FileBridge.__init__` 持有 `_cache`（`SqliteMetadataCache`）与 `_workspace_store`（`WorkspaceStore`），`set_workspace_dir` 惰性创建二者；`open_file` 在成功打开/编码解析后调用 `set_workspace_dir`、`_ensure_cache`、`_update_json_metadata`、缓存查询，再插入会话并发 `operationStarted("indexing")` 启动 `IndexingWorker`。
- 现有所有使用 `_cache` / `_cache_store` / `_workspace_store` 的读取路径已按 `None` 分支处理（如 `open_file` 缓存查询、`_write_cache`、`_start_pipeline`、`get_cache_config`、`search_mixin._session_and_store`、`WorkspaceStore` 相关 API 的 try/except 与 None 检查）。
- 现有损坏恢复：`WorkspaceStore` / `SqliteMetadataCache` 只对明确损坏消息隔离重建，权限/锁/OSError 原地抛出（`storage-corruption-recovery` spec 与 `test_sqlite_corruption_recovery.py` 固化）。
- 索引进度：`IndexingWorker.progress` 每 100 万行 emit 百分比；前端 `IndexingOverlay` 与顶部进度条由 `indexingFileIds` / `isProcessing` / `loadingProgress` 驱动。
- 滚动几何：`MAX_SCROLL_HEIGHT = 30_000_000`，`computeScrollGeometry` 将物理 `scrollTop` 映射到逻辑位置；ruler 是滚动容器兄弟节点（`absolute right-0 top-0`，宽 12，`pointer-events: none`），不贡献 `scrollHeight`。

## Decisions

### 1. 工作区持久化降级放在 `FileBridge` 边界

- `_ensure_cache()` 捕获 `(OSError, sqlite3.Error)`：`self._cache = None`、记录 `self._cache_unavailable_dir = self._workspace_dir`、输出 `[Cache]` 日志并返回；同一工作区后续调用直接返回，不再 mkdir/连接。
- `_get_workspace_store()` 捕获 `(OSError, sqlite3.Error)`：丢弃未初始化成功的引用、记录 `self._workspace_store_unavailable_dir = root`、返回 `None`；同一工作区后续直接返回 `None`。
- `set_workspace_dir` 切换目录时清空两个不可用标记；切回/切到可写工作区即可重建持久化。`set_workspace_dir` 仅在 store 非 None 时打印 switched 日志。
- 不在 `FileBridge` 外捕获构建函数异常，避免破坏「权限错误必须向上抛出、不隔离文件」的既有契约；损坏隔离仍由 `WorkspaceStore` / `SqliteMetadataCache` 内部处理。
- 不将持久化回退到全局目录（`index-metadata-cache` / `test_cache_workspace.py` 要求缓存随工作区）；无缓存时仅使用内存态与 session 内存偏移。

### 2. 索引期间管线延迟到 `fileLoaded` 之后

- `LogSession` 增加 `indexing: bool = False`、`pending_pipeline: bool = False`。
- `open_file` 在启动 `IndexingWorker` 前置 `session.indexing = True`；索引错误回调清除 `indexing` 并 emit `operationError`。
- `_start_pipeline` 入口发现 `session.indexing` 时仅置 `pending_pipeline = True` 并返回：任何 `sync_layers`/`search_ripgrep` 都不在零偏移阶段计算或 emit `pipelineFinished`/`operationStatusChanged("ready")`。
- `_on_indexing_finished` 在 `fileLoaded.emit` 之后获取会话读锁清除 `indexing`；若 `pending_pipeline` 为真且会话仍有效且未关闭，则启动一次管线。这样 `fileLoaded` 先到达前端建立正确总行数，再应用待处理图层/搜索，不出现 0 行覆盖，且与并发 `sync_layers` 的延迟改动互斥。
- `_sync_decorations_locked` / `_emit_refresh_signal` 在索引期间同样跳过刷新信号与 stats worker，避免 `sync_decorations` 也误发 `pipelineFinished(0,0)`。
- 前端 `App.onPipelineFinished` 用 `indexingFileIdsRef` 守卫：文件仍在索引时忽略 `pipelineFinished`，避免异常/迟到信号清掉进度与行数；`onOperationStarted("indexing")` 同步加 ref，`onFileLoaded`/`onOperationError("indexing")` 同步删 ref。

### 3. Overview Ruler 不遮挡原生滚动条并可拖动全量定位

- `useViewerGeometry` 在 `measureViewport` 中计算 `scrollbarWidth = max(0, offsetWidth - clientWidth)` 并随 `totalLines` 变化重测；`LogViewer` 将 ruler 定位为 `right: scrollbarWidth`，保留 native 滚动条完整可交互；ruler 仍为绝对定位兄弟节点，不进入滚动容器，不改变 `scrollHeight`。
- 新增纯函数（`viewerGeometry.ts`）：
  - `computeRulerGeometry(scrollTop, maxPhysicalScroll, viewportHeight, realTotalHeight)` → `thumbHeight`（最小 5px，按可见行比例）与 `thumbTop`（按物理滚动比例在 track 内移动）；
  - `rulerPointerYToScrollTop(y, viewportHeight, thumbHeight, maxPhysicalScroll)` → 以指示条中心跟随指针并将 y 映射到 `[0, maxPhysicalScroll]`，保证顶部到底部覆盖全量滚动。
- ruler 指针事件使用 pointer capture：`pointerdown` 定位并捕获，`pointermove` 持续拖动，`pointerup/cancel` 释放；`touch-action: none`。
- ruler 自身挂非被动 `wheel` 监听，复用 `wheelDeltaToLogicalPx` 与缩放比反算，保持滚轮在 ruler 上仍按逻辑行滚动，不因覆盖层阻断滚轮。
- 保留原有图层分布、书签与视口指示渲染，只把指示定位改为新纯函数结果。

## Alternatives Considered

- **只把 ruler 的 `pointer-events` 设为 `none` 并依赖原生滚动条**：不能解决指示条视觉误导，且窄滚动条/覆盖式滚动条环境下拖拽命中差；改为 ruler 自身可交互并让出原生滚动条更直接。
- **在工作区不可写时回退到临时目录/全局目录存 cache.db/workspace.db**：违反缓存/工作区状态随工作区 `.loglayer` 的既有规范，且临时目录状态跨会话丢失；选择无持久化降级而非偷偷换存储位置。
- **只在 `FileBridge` 捕获所有 `Exception` 忽略全局异常**：会掩盖真实编程错误且丢失日志；仅捕获存储初始化的 `(OSError, sqlite3.Error)` 并记录诊断日志。
- **前端单独防抖/过滤空 sync_all**：无法覆盖所有入口（重连恢复、图层恢复、sync_decorations 等），根因在后端索引未完成就运行管线；前后端同时加守卫更稳妥。

## Test Strategy（ATDD）

- 失败测试先行（红）：
  - `tests/unit/test_workspace_unavailable_degradation.py`：`.loglayer` 为普通文件（跨平台）与 POSIX 只读目录下 `open_file` 成功并加载全部行；`get_workspace_state` 返回空、`set_workspace_state` 返回 False、`get_workspace_files` 为空且不抛错；重复操作不反复重试初始化（monkeypatch 计数）；切到可写工作区后缓存与工作区持久化恢复；缓存初始化失败但 workspace 可用时持久化仍工作，反之亦然。
  - `tests/unit/test_indexing_progress_isolation.py`：用带 gate 的真实 `IndexingWorker` 子类延迟索引完成，索引中调用 `sync_layers("[]", "")` 不得 emit `pipelineFinished`/`operationStatusChanged("ready")`；释放后先 `fileLoaded(N)` 再 emit 行数为 N 的 `pipelineFinished`；索引中配置过滤图层在完成后应用为过滤结果。
  - `frontend/src/utils/viewerGeometry.test.ts`：ruler 几何与指针映射纯函数（0 行、普通文件、30M 缩放文件、边界夹取）。
  - `frontend/src/components/LogViewer.ruler.test.tsx`：mock 容器宽度 500/clientWidth 490 → ruler `right: 10px`，非 `pointer-events: none`；pointerdown 到中部/底部把容器 `scrollTop` 映射到物理全量范围。
- 实现后运行：pytest 相关单测、frontend vitest、tsc/eslint/build；手动/Playwright 验证大文件索引进度持续可见与 ruler 拖拽可达底部。


## 重写分支（Rust 原生宿主）落地映射（2026-12-27）

- **工作区不可写降级**：`AppState::with_workspace` 仅在文档成功原子落盘时返回成功；`put_workspace_state`/`put_workspace_files` 写作失败返回失败/错误，读取降级为空默认值；`Session::open` 与校验失败不修改工作区/会话；测试见 `crates/loglayer-local/src/host.rs::unavailable_workspace_degrades_open_and_conversion_fallback`、`encoding_switch_rejects_invalid_target_and_preserves_session`。
- **索引进度隔离**：重写宿主 `OpenFile` 仅在阻塞打开/索引完成后提交 `FileLoaded` 与快照；提交前 `apply_view` 找不到会话不会发出 `pipelineFinished`；前端保留 `indexingFileIdsRef` 守卫忽略提前信号（`App.tsx`）；测试见 `host.rs::intermediate_state_is_invisible_until_open_commits`。
- **Overview Ruler / 滚动定位**：以自绘 `VirtualScrollbar`（44px 最小滑块、拖动/轨道点击、ARIA）替代原生滚动条拖动方案，满足大文件全量定位；Overview Ruler 仅在存在标记时渲染于滚动条左侧独立列，移除其滚动位置指示与指针拦截（原 `LogViewer.ruler.test.tsx` 由 `LogViewer.scrollbars.test.tsx`、`VirtualScrollbar.test.tsx`、`tests/e2e/test_large_scroll_ergonomics.py` 替代）。
- **验证命令**：`cargo test --workspace`、`npm test`、`python3 -m pytest tests/e2e -m "e2e and not heavy" -q`、heavy `tests/e2e/test_large_scroll_ergonomics.py`、`npm run build`。
