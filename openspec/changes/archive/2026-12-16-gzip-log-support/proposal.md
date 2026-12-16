# Proposal

## Why

LogLayer 只能打开未压缩的本地文件（mmap 直接映射），而运维现场大量历史日志是轮转后的 `.log.gz`。目前打开 `.gz` 会把压缩二进制当作文本索引（乱码/无意义结果），且工作区递归日志列表不会收录 `.gz` 文件，导致用户无法分析归档日志。

## What Changes

- 新增压缩日志只读支持：识别 `.gz`（大小写不敏感），流式解压到工作区 `.loglayer/decompressed/` 缓存（原子写入、按源文件真实路径+mtime_ns+size 哈希命名、复用已完整解压缓存、源文件变化生成新缓存并清理旧缓存），失败回退系统临时目录。
- 打开 `.gz` 时沿用现有 mmap 索引/搜索/过滤管线读取解压缓存，但会话保留源路径用于展示、工作区历史与书签键；`fileLoaded`、`file_info`、导出文件名均报告原始 `.gz` 路径/名称，`size` 与 `lineCount` 反映解压后的可读内容。
- 编码检测/手动切换、JSON Lines 元数据、行读取、搜索/图层管线、级别统计、导出等全部基于解压内容工作；损坏/非法 gzip 打开失败并返回 `false`（不留下会话）。
- 压缩会话不支持实时监视：`check_file_watch` 返回 `state: "unavailable"` 且不创建监视任务、不把压缩字节当追加日志解析。
- 工作区递归日志列表 `get_log_files_recursive` 与前端文件夹上传过滤包含 `.gz` 文件；文件选择输入 accept 增加 `.gz`。
- 新增单元/集成验收测试覆盖解压缓存、编码/JSON 元数据、书签跨重开、监视不可用、损坏文件与目录收录；更新 README 说明限制（只读、无实时监视）。

## Capabilities

### New Capabilities

- `compressed-log-reading`: 压缩日志（`.gz`）的只读解压缓存、全链路分析等价性、书签持久化与实时监视降级契约。

### Modified Capabilities

（无）

## Impact

- 后端：新增 `backend/loglayer/compressed.py`；`backend/loglayer/bridge/session.py` 增加 `source_path`/`compressed`；`file_bridge.py` 打开/展示/书签/监视/导出路径适配；`bridge/utils.py` 日志文件扩展名收录 `.gz`；`cli.py` `/api/file_info` 返回源路径。
- 前端：文件夹上传过滤与文件输入 `accept` 纳入 `.gz`（`useFileManagement.ts`、`App.tsx`）；其余交互复用现有文件打开流程。
- 测试：新增 `tests/unit/test_compressed.py`、`tests/integration/test_gzip_log_support.py`。
- 文档：`README.md` 中英补充压缩日志说明。
- 兼容性：未压缩文件路径行为不变；`.gz` 变为只读快照视角（不修改原文件、不提供实时追加）。
