# Design

## 根因

`compressed::source_ids` 用 `fnv1a(canonical_path)` 作为 source_id，用 `fnv1a("<mtime_ns>-<len>")[..12]` 作为 snapshot 片段；`prepare_in_dir` 只要目标文件存在就跳过解压。内容变化但大小与 mtime 相同（或 mtime 被恢复）时缓存键碰撞，复用陈旧解压文本。

这与文件监视的快照防线（round 33/79：size+mtime+dev/ino+ctime+内容采样指纹）属于同一族「仅以弱元数据充当内容版本」缺陷。

## 修复

- 在 `source.rs` 暴露 crate 内 `file_content_fingerprint(path)`：≤512KiB 整文件哈希；更大文件按头部 16KiB、尾部 16KiB 与 32 个均匀 16KiB 窗口流式哈希（不整读、不 mmap），采样顺序与 `content_fingerprint` 一致。
- `compressed::source_ids` 的 snapshot 哈希输入包含：
  - `mtime_ns`、`len`；
  - 平台文件身份（Unix `dev/ino/ctime` 纳秒；Windows `creation_time`；其它平台跳过）；
  - `file_content_fingerprint` 结果。
- 旧缓存文件仍按 `source_id-` 前缀由 `cleanup_stale` 清理，文件名长度/格式不变（12 位 hex 片段）。

## 权衡

- 缓存命中会额外读取 ≤512KiB（小文件整文件读取，大文件仅采样窗口）计算指纹；相对每次解压/读取整份解压文本开销有界且远小于重新解压。保持 `native-log-engine` 常驻内存与打开预算不变。
- 内容采样指纹是既有 `SourceFile` 增量追加防线同一策略；元数据（ctime/dev/ino/creation_time/mtime/len）同时参与，恢复 mtime 的原地改写也会因 ctime/内容变化失效。
