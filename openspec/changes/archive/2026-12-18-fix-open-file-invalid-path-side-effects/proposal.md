# Proposal

## Why

`FileBridge.open_file` 在确认路径存在后立即 `set_workspace_dir(父目录)` 并 `_ensure_cache`，且未区分目录/普通文件；随后 `open_session_mapping`/`resolve_encoding` 才可能失败：

- 打开目录路径或空路径（解析为 cwd）会失败返回 False，但已把工作区/缓存切换到父目录，并在父目录创建 `.loglayer/cache.db`/`workspace.db`；
- 若父目录存在旧持久化文件，还会触发 `_cleanup_legacy_files` 删除动作；
- 打开文件时传入非法编码，同样在失败前切换工作区并创建 `.loglayer`。

失败请求不应产生工作区/缓存持久化副作用。

## What Changes

- `open_file` 在 `exists` 后校验 `isfile`，目录/特殊文件直接返回 False。
- 常规文件先打开映射并解析编码，成功后才执行 `set_workspace_dir`/`_ensure_cache`；gzip 保持先准备解压目录的既有顺序。
- 新增 `tests/unit/test_open_file_side_effects.py` 3 例（目录、空路径、非法编码）验证失败路径不切换工作区、不创建 `.loglayer`。

## Capabilities

### Modified Capabilities

- `file-open-side-effects`（新增）：打开失败路径不得产生工作区/缓存持久化副作用。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、新增 `tests/unit/test_open_file_side_effects.py`。
