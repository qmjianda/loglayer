# Design

## Context

参见 `proposal.md`。当前实现中各条内容路径各自硬编码 UTF-8：

- `bridge/line_content.py`、`line_reader.py`、`workers.py`、`level_stats.py`、`search_matching.py` 直接 `decode("utf-8")`；
- `time_index.py` 的快速路径把时间正则按 UTF-8 编码成 bytes，对 UTF-16 行字节无效；
- `rg_command.py` 没有编码参数，`rg_process.py` 已有 `encoding` 参数但只用于子进程 stdout 解码；
- `vfs.py` 中有一段未接入主流程的 BOM/`chardet` 原型；
- 状态栏写死 “UTF-8” 与“编码切换暂不可用”。

文件行的物理索引由字节偏移构成，因此编码会影响两件事：行分隔符字节序列（UTF-16 为 `0A 00` / `00 0A`，UTF-8/GBK 等为 `0A`）以及首行 BOM 跳过；搜索/过滤/统计/时间索引则必须把同一编码同时交给 ripgrep 与 Python 解码器。

## Goals / Non-Goals

**Goals:**

- 用单一编码注册表驱动解码、行分隔、BOM、ripgrep 参数与前端展示，新增编码只改注册表。
- 自动检测覆盖 UTF-8（含 BOM）、UTF-16 LE/BE（含/不含 BOM）、GBK/GB18030，并支持 Big5、Shift_JIS、EUC-JP、EUC-KR 与常见单字节编码。
- 读取、搜索、过滤、统计、时间索引、导出、文件监视与缓存对同一文件使用同一编码；手动切换后结果立即一致。
- 保持 UTF-8 大文件索引/搜索性能路径不变，默认快速路径零额外依赖调用。

**Non-Goals:**

- 不支持被 ripgrep/encoding_rs 拒绝的编码（如 UTF-32、ISO-2022-JP 变体）作为可选项；检测到未支持编码时回退 UTF-8 并允许手动切换。
- 不做跨文件工作区搜索的逐文件自动编码检测（仍使用 ripgrep 默认 BOM/UTF-8 行为）。
- 不做编码自动检测结果持久化；手动切换为当前会话覆盖，重新打开文件默认恢复自动检测。
- 不改动导出文件的目标编码（导出仍输出 UTF-8 文本）。

## Decisions

### 1. 编码检测：BOM + 启发式 + chardet 5.2

候选方案对比（本地使用 GBK/GB18030/Big5/Shift_JIS/EUC-KR/单字节样本实测）：

| 方案 | 优点 | 问题 | 结论 |
|------|------|------|------|
| `charset-normalizer` 3.4 | MIT、维护活跃、纯 Python | 中文短样本与部分样本窗口把 GBK 判成 `cp949`/`euc_jis_2004`/`iso8859_5`，Shift_JIS 判成 `gb18030`；CJK 误判直接影响中文日志主场景 | 不采用 |
| `chardet` 5.2 | Production/Stable、成熟、对 CJK 长/短样本实测稳定（GBK→GB2312、Big5/Shift_JIS/EUC-KR 正确） | LGPL-2.1+，非 UTF-16 无 BOM 检测弱；旧版本对 GB18030 扩展字符只报 GB2312 | 采用（显式声明依赖，动态导入） |

检测顺序（避免检测器误杀强信号）：

1. BOM：UTF-8 BOM → `utf-8`；UTF-16 LE BOM → `utf-16-le`；UTF-16 BE BOM → `utf-16-be`。BOM 偏移由行索引跳过，解码器不需要 `-sig`/BOM 版 codec。
2. 无 BOM UTF-16 启发式：样本中偶数位/奇数位出现大量 `0x00` 且另一侧没有时判为 UTF-16 BE/LE（日志中的时间戳、空格、换行会提供足够 NUL 字节）。
3. 严格 UTF-8 校验（`codecs.getincrementaldecoder("utf-8").decode(sample, final=False)` 容忍样本尾部截断）；纯 ASCII 也落到 UTF-8，避免检测器开销。
4. `chardet.detect(sample)`（前 64KB，置信度阈值 0.3）：别名归一化——`GB2312/GBK` 在严格 GBK 解码失败时升级为 `gb18030`，`cp949→euc-kr`，`utf-16`/`utf-8` 等归一化；检测结果不在注册表则回退 UTF-8。对很短的 CJK 样本（chardet 易误判为单字节/低置信度）用 chardet 自带的 GB2312/Big5/Shift_JIS/EUC-JP/EUC-KR 字频分布模型给候选解码打分兜底，确保 GBK/GB18030/Big5/日韩短样本可识别。
5. 无法识别或空文件 → `utf-8`（来源 `fallback`）。

不采用“只靠检测器”：UTF-16 无 BOM 和纯 ASCII 的强信号应确定性处理，且 UTF-8 必须走零检测开销快速路径。

### 2. 注册表与统一解码接口

新增 `backend/loglayer/encoding.py`：

```python
@dataclass(frozen=True)
class EncodingInfo:
    id: str                 # API/会话稳定 id：utf-8, utf-16-le, gbk ...
    label: str              # UI 展示：UTF-8, UTF-16 LE, GBK ...
    python_codec: str       # Python codec
    rg_encoding: str | None # ripgrep --encoding 标签（utf-8 为 None 以保持旧行为）
    line_break: bytes       # b"\n" 或 b"\n\x00" / b"\x00\n"
    bom: bytes = b""
    aliases: tuple[str, ...] = ()
    # 派生：ascii_compatible 由 line_break 是否为单字节 \n 决定
```

- 注册表：`utf-8`、`utf-16-le`、`utf-16-be`、`gbk`、`gb18030`、`big5`、`shift_jis`、`euc-jp`、`euc-kr`、`windows-1252`、`windows-1251`；`normalize_encoding()` 用别名表（`utf8`、`utf_8`、`gb2312`、`cp936`、`sjis`、`cp949`、`latin1`、`iso-8859-1` 等）解析大小写/下划线变体。
- 供所有路径调用的函数：`get_encoding_info(id)`、`detect_encoding(sample)`（返回 `DetectionResult(encoding, source, confidence)`）、`resolve_encoding(requested, sample)`、`decode_bytes(data, encoding, errors)`、`scan_line_offsets(mm, size, encoding)`。
- `utf-8` 的 `rg_encoding=None`：不改变现有 rg 默认行为与参数快照；其他编码显式传 `--encoding`（encoding_rs 标签，如 `utf-16le`、`utf-16be`、`shift_jis`、`windows-1252`）。实测 rg 15.1 接受这些标签并能正确转码输出 UTF-8；`--encoding` 放在模式参数之前、`--` 目标之前。

### 3. 行偏移与 BOM：编码感知索引

- 行分隔符来自 `EncodingInfo.line_break`：单字节编码仍用 `re.finditer(b"\n", mmap)` 快速路径；UTF-16 使用对应两字节模式。`offsets[0]` 在存在 BOM 时设为 BOM 长度，因此首行内容自然不含 U+FEFF；尾部换行清理逻辑保持不变。
- 共享 `scan_line_offsets` 供 `IndexingWorker`、`LocalFileProvider` 与编码切换使用；`IndexingWorker` 旧签名的默认编码仍为 UTF-8，现有调用无需改变。
- 文件监视 `scan_append` 接收 `line_break`：追加区间按编码分隔符切分，并处理两字节分隔符跨 chunk 边界；`build_watch_candidate` 的“文件是否以换行结尾”也按编码判断。文件被替换/重写/截断且当前不是手动编码覆盖时，重新用检测器识别编码并同步更新会话。
- 编码切换时，若新旧编码行分隔符布局相同（如 GBK↔GB18030）可复用现有 offsets；布局不同（UTF-8↔UTF-16 或 BOM 状态变化）时重新扫描。实现上保守统一重建 offsets 也可接受，但需确保锁内一致。

### 4. 各路径贯通

- `LogSession` 增加 `encoding`、`encoding_source`（`bom`/`utf-8`/`utf-16`/`detected`/`user`/`fallback`）、`encoding_override`。
- `LineContentView` / `LineReader` 用会话 codec 解码；`LineReader` 暴露 `byte_searchable`（ASCII 兼容单字节编码为 True，UTF-16 为 False），`time_index._read_key` 在不可按字节搜索时退回解码后的整行正则，避免 UTF-16 时间戳漏匹配。
- `rg_command.base_args/build_command` 增加 `encoding` 参数并生成 `--encoding <label>`。`PipelineWorker`、`StatsWorker`、`search_matching.compute_search_matches`、`level_stats.scan_log_level_stats` 接收会话编码并传递；三者已经或显式以 UTF-8 解码 rg 输出（rg 开启 `--encoding` 时输出统一转码为 UTF-8）。
- `StatsWorker` 的 `RgProcessChain` 明确设置 `encoding="utf-8", errors="ignore"`，避免 Windows 默认代码页差异；`LevelStatsService` 的缓存键与增量合并（`append`）包含编码并用会话 codec 解码新增块。
- `FileBridge._start_pipeline`、watch 刷新、`_refresh_watched_file` 的 fast-append 搜索/过滤分支、`get_log_level_stats` 全部传入 `session.encoding`；导出复用 `LineContentView` 即自动获得编码支持。
- `VFS LocalFileProvider` 移除未接线的 `chardet` 原型，统一走 `encoding.py` 的检测、偏移与解码，保证 provider 元数据编码与主流程一致。

### 5. 缓存键与编码切换

- 持久化行偏移缓存 `file_index_cache` 增加 `encoding` 列（`ALTER TABLE` 兼容旧库，旧行默认 `utf-8`）；`CachedFileIndex` 带 `encoding`，`get_offsets(file_path, encoding)` 校验编码匹配否则 miss 重建；内存热缓存 key 含 `(file_path, encoding)`。
- 计算缓存：`compute_layers_hash` / `compute_query_hash` 接受可选 `encoding`，默认 UTF-8 保持旧 hash 不变，非 UTF-8 将编码纳入 hash，避免 GBK 与 UTF-8 结果串缓存。
- 新增 `FileBridge.set_file_encoding(file_id, encoding)`（`encoding="auto"` 恢复检测）：
  1. 校验/归一化目标编码，非法返回 False；
  2. 锁内更新会话编码与来源；若编码变化，清空 `processing_cache`/`rendering_cache`/`time_index_cache`，使该文件缓存失效并重建 offsets；
  3. 更新 stats 缓存失效，重新执行 `_start_pipeline`（若有图层/搜索），发出带新编码字段的 `fileLoaded` 信号；前端凭信号更新状态栏与行数。
- 首开 `open_file(file_id, file_path, encoding=None)` 支持可选编码覆盖，默认自动检测；所有 `fileLoaded` 载荷（缓存命中、空文件、索引完成、编码切换）统一附加 `encoding`、`encodingLabel`、`encodingSource`。

### 6. 前端状态栏与文档

- `FileData`/`FileLoadedInfo` 增加可选编码字段；`StatusBar` 增加 props：`encoding`、`encodingLabel`、`encodingSource`、`onEncodingChange`、`encodingOptions`（默认内置与后端注册表一致的选项列表，含 `auto` 自动检测）。
- 状态栏用真实 `<select>`/按钮控件（`aria-label="文件编码"`、`cursor-pointer`，非伪下拉）：自动检测来源显示“自动检测 (GBK)”；手动来源显示所选编码。切换调用 `POST /api/set_file_encoding`，失败时 `showToast` 报错且保持原编码。设置面板仍不包含“文件编码”项。
- 帮助页与中英文 README 更新为“自动检测常见编码（UTF-8/UTF-16/GBK/GB18030 等），状态栏可手动切换”；保持文档契约测试同步更新。

## Risks / Trade-offs

- **chardet 为 LGPL-2.1+ 依赖** → 单向动态导入、不修改源码；wheel/离线包保留其 LICENSE，避免静态拷贝进业务代码；在 design/proposal 中记录选型理由。若后续许可证不可接受，注册表 interface 可替换检测器而不影响各数据路径。
- **检测器仍可能误判短文件/罕见编码** → 永远提供手动切换与“自动检测”回退；GBK/GB18030 在检测后做严格解码升级检查；BOM 与 UTF-8 快速路径优先，避免常见场景误判。
- **UTF-16 行索引与时间预过滤复杂** → 统一用 `line_break` 字节模式 + `byte_searchable=False` 回退解码正则；补充 UTF-16 读取/搜索/时间过滤/导出/watch 单测。
- **大文件性能回退** → UTF-8 默认 `rg_encoding=None`、单字节 `line_break` 用原 `re.finditer` 路径、检测只读前 64KB；编码切换仅用户触发，重建 offsets 可接受。
- **缓存旧数据兼容** → 旧 `file_index_cache` 行迁移为 `utf-8`；旧 UTF-8 hash 保持；非 UTF-8 使用新 key 空间，不会读到旧结果。
- **手动覆盖与文件监视冲突** → 手动覆盖时文件重写也沿用用户编码；自动模式下文件替换才重新检测，避免后台刷新悄悄改掉用户选择。
