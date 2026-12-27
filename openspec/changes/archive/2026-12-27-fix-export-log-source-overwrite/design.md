# Design

## 根因

1. `export_logs` 以 `File::create(output_path)` 先截断目标，再从 `ExportSnapshot` 的只读 mmap 流式读取源行。输出路径等于源文件时，截断使 mmap 访问越过新 EOF，Linux 触发 `SIGBUS`；同时源日志被破坏。
2. `export_visible_content` 硬编码 `Some(100_000)`，`export_logs` 传 `None`，与旧 Python 统一 `max_lines=100000` 语义及规范漂移。

## 修复

- `access::paths_refer_to_same_file(left, right)`：双方 `canonicalize` 成功时比较真实路径（Windows 忽略大小写）；Unix 额外比较元数据 `(dev, ino)` 以识别硬链接。任一解析失败返回 false（不存在的输出路径不可能与已存在源文件同文件）。
- `export_logs` 在 `File::create` 前对 `snapshot.source_path` 与 `snapshot.source.path`（gzip 解压派生文件）分别执行同文件判定，命中直接返回 `InvalidInput`，不产生任何文件系统写入。
- `MAX_EXPORT_LINES` 下沉至 `loglayer_core::export`，两个导出入口引用同一常量；前者返回 `truncated`，后者按旧 Python 行为静默截断。

## 兼容性

- 仅拒绝“输出覆盖当前打开源文件”这一破坏性操作；导出到其他已存在文件仍按原有覆盖语义。
- 不超过 100,000 行的 `export_logs` 行为不变。
