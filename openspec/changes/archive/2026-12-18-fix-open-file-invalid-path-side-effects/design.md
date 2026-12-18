# Design

## Context

`open_file` 原顺序：exists 检查 → set_workspace_dir/_ensure_cache → session 创建/映射打开/编码解析。映射打开是系统调用，对目录抛 IsADirectoryError；编码非法抛 ValueError。两者外层 catch 返回 False，但工作区已切换、`.loglayer` 已创建。

## Decisions

- 显式 `os.path.isfile(resolved_path)` 校验，目录/特殊文件早退（打印 `[Bridge] Not a file`）。
- 常规模块顺序调整为：建 session → 打开 mmap → 编码解析 → 成功后切换工作区/ensure_cache → JSON 元数据；失败时仅关闭 session，不触碰 workspace/cache。
- gzip 解压需要 `_workspace_dir` 临时目录，保留 gzip 预切换逻辑，避免改变压缩文件行为。

## Risks

- 低风险：仅改变失败路径的副作用顺序；合法文件打开流程与缓存命中顺序不变（已跑 cache/encoding/compressed 相关测试）。
