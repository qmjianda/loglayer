# Proposal

## Why

PR #86 让常规文件在成功打开并解析编码后才切换工作区/缓存，但 gzip 分支仍先 `set_workspace_dir` + `_ensure_cache` 再解压：

- 损坏 `.gz` 文件打开失败时，工作区状态已被切换，父目录创建 `.loglayer` 数据库（甚至触发遗留文件清理）；
- `materialize_gzip` 解压失败时还会残留新建的空 `.loglayer/decompressed` 目录，并对损坏数据先回退临时目录重试（无意义二次失败）。

## What Changes

- `open_file` gzip 分支使用“现有工作区或目标文件目录”作为解压缓存目录传入 `materialize_gzip`，但不提前 `set_workspace_dir`；只有随后编码解析成功才走统一的工作区切换/`_ensure_cache`。
- `materialize_gzip` 区分损坏/截断 gzip（`BadGzipFile`/`EOFError`/`zlib.error`）与目录不可写 `OSError`：前者不重试临时目录，且失败时清理本次新建的空缓存目录（及空 `.loglayer` 父目录）；后者保留临时目录回退。
- 新增损伤 gzip 无副作用测试与合法 gzip 正常打开回归测试；同步 OpenSpec `file-open-side-effects`。

## Capabilities

### Modified Capabilities

- `file-open-side-effects`：补充 gzip 失败路径无工作区/目录副作用与成功路径兼容契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/compressed.py`、`tests/unit/test_open_file_side_effects.py`。
