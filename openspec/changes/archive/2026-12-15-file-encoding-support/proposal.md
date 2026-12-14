# Proposal

## Why

LogLayer 的读取、搜索、过滤、统计、时间索引与导出路径全部按硬编码 UTF-8 解码，README 与帮助页也明确声明“非 UTF-8 日志可能出现替换字符或匹配不完整”。实际日志中常见 GBK/GB18030、UTF-16（含/不含 BOM）与 UTF-8 BOM，中文日志在这些场景下当前不可用；状态栏只显示只读的 `UTF-8`，无法手动纠正自动检测。编码支持是 0.1.4 之后既定的 P2 能力，需要先选择成熟方案并统一数据流，而不是在某个读取点临时补解码。

## What Changes

- 新增统一的编码注册表与检测模块：BOM 优先识别，UTF-16 无 BOM 启发式，严格 UTF-8 校验，其余交给成熟检测器；定义稳定编码 id、显示标签、Python 解码器与 ripgrep 编码名映射。
- 打开文件与文件加载完成信号携带编码元数据（id、标签、来源）；新增手动切换编码 API，切换后重建行偏移/缓存并刷新前端视图，支持恢复“自动检测”。
- 贯通全部文件内容路径：行读取/预取、搜索匹配、原生/逻辑过滤管线、级级别统计与增量合并、时间范围预过滤、导出、文件监视（追加/截断/替换）都使用会话编码；ripgrep 调用传递对应 `--encoding`。
- 持久化行偏移缓存与过滤/搜索缓存区分编码；编码切换时使旧派生缓存失效，避免命中旧编码结果。
- 状态栏编码标识改为真实可用的编码选择器：显示自动检测结果或手动选择，支持切换与恢复自动检测；帮助页与 README 更新编码支持说明。
- 新增运行依赖 `chardet>=5.2,<6`（成熟检测器，约束文件同步），并保留 UTF-8 默认快速路径，避免无 BOM 的普通 UTF-8 日志承担检测开销。

## Capabilities

### New Capabilities

- `file-encoding-support`: 自动检测与手动切换日志编码，并在读取、搜索、过滤、统计、时间索引、导出、文件监视与缓存中保持同一编码语义。

### Modified Capabilities

- `app-shell-controls`: 状态栏不再把编码显示为只读说明，而是展示检测到的编码并提供可操作的手动切换控件（含自动检测选项）；设置面板仍不包含未接线设置项。
- `documentation-accuracy`: README 与帮助页不得再声称只支持 UTF-8，需与实际编码检测和切换能力一致。

## Impact

- 后端：新增 `backend/loglayer/encoding.py`；修改 `bridge/`（`file_bridge.py`、`session.py`、`line_content.py`、`line_reader.py`、`workers.py`、`search_matching.py`、`level_stats.py`、`file_watch.py`、`rg_process.py` 调用点）、`rg_command.py`、`metadata_cache.py`、`cache_keys.py`、`vfs.py`、`time_index.py`、`cli.py`；新增/更新单测与集成测试。
- 前端：`StatusBar.tsx`、`App.tsx`、`bridge_client.ts`、`types.ts`、`hooks/useBridge.ts`、`hooks/useFileManagement.ts`、`HelpPanel.tsx` 与相关 vitest。
- 依赖与打包：`pyproject.toml`、`constraints.txt` 增加 `chardet>=5.2,<6`（离线包会自动收集 wheel）。
- API：`open_file` 可选 `encoding` 参数；新增 `POST /api/set_file_encoding`；`fileLoaded` 载荷新增编码字段。
- 兼容性：默认 UTF-8 日志行为与既有缓存键保持兼容；非 UTF-8 文件首次打开可能因检测与重建索引增加一次性开销。
