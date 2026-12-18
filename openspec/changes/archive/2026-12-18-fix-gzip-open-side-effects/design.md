# Design

## Context

gzip 解压需要缓存目录；原实现先切换 workspace 再解压。`materialize_gzip` 将 `BadGzipFile`（OSError 子类）视为缓存不可写而回退临时目录，且 `_prepare_in_dir` 已创建空目录未清理。

## Decisions

- `open_file` gzip：`target_workspace = self._workspace_dir or os.path.dirname(resolved_path)` 传给 `materialize_gzip`，不改变 bridge workspace；后续通用“编码成功后切换工作区/ensure_cache”逻辑覆盖 gzip。
- `materialize_gzip` 先捕获 `(gzip.BadGzipFile, EOFError, zlib.error)`：清理本次新建目录后直接 raise；仅其他 OSError 尝试临时目录回退。清理只对本次新建目录（记录 dir/parent 是否存在），`.loglayer` 非空时 rmdir 自动失败不影响其他数据。
- 保持成功解压缓存位置（目标工作区 `.loglayer/decompressed` 或临时回退目录）不变。

## Risks

- 低风险：仅改变失败清理/重试路径与工作区切换时机；合法 gzip 打开与缓存复用已验证（新增合法 gzip 打开测试 + compressed 既有测试）。
