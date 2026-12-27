# Design

- **基线内容**：`ExportSourceBaseline` 在会话锁内捕获磁盘元数据（`watch::read_meta`）与 `file_content_fingerprint`；捕获前后元数据必须一致，且指纹必须等于 `SourceFile` 打开时记录的采样指纹（超 512KiB 时头尾 + 32 均匀窗口，与 gzip 缓存/watch 前缀校验共用同一采样契约）。
- **校验时机**：`write_export` 在读取任何窗口前校验一次、全部窗口写出后再次校验；任一失败返回 `ExportError::SourceUnavailable`。
- **分享防线**：两个导出 RPC 都走 `ExportSnapshot::write_export`；`export_logs` 在创建输出前预检，失败时删除未完成输出；避免复制粘贴式校验。
- **局限**：>512KiB 文件若在未采样中间区被改写且元数据被完全恢复可能漏检（与轮 2 gzip 缓存同一残留风险）；其他热路径读取（read_visible_lines 等）高频调用不在本轮逐次指纹校验范围，后续按性能预算评估。
