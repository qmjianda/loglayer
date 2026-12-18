# Proposal

## Why

第 36 轮（PR #92）修复了损坏 gzip 的打开副作用，但合法 `.log.gz` 搭配非法显式编码时，`open_file` 仍会先 `materialize_gzip` 解压并写出 `.loglayer/decompressed/<hash>.log`，随后编码校验失败返回 False：打开失败却在文件目录残留 `.loglayer` 缓存文件。

## What Changes

- `open_file` 在解析路径/文件类型检查之后、进入 gzip 解压之前，使用 `get_encoding_info` 预校验非 `auto` 的显式编码；非法编码直接返回 False，不产生任何解压缓存/目录副作用。
- 后置 `resolve_encoding` 仍保留，行为对合法编码与自动检测不变。
- 新增回归测试：合法 gzip + 非法编码 → 返回 False、`_workspace_dir` 不切换、目录不创建 `.loglayer`。

## Capabilities

### Modified Capabilities

- `file-open-side-effects`：非法编码失败路径覆盖 gzip 解压缓存（显式编码前置校验，零副作用）。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/unit/test_open_file_side_effects.py`。
