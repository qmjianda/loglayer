# Proposal

## Why

`host.rs::search_workspace_impl` 对目录中的 `.gz` 文件直接 `SourceFile::open(&path, &path, is_gzip_path(&path), ...)`，只把 `compressed` 标成 true 却把**压缩字节**当作日志文本做编码探测、逐行解码和匹配，未解压：

- 工作区搜索永远无法命中 gzip 日志的真实内容（或出现压缩字节乱码匹配）；
- `walk_workspace_files` 已收录 `.gz`，与 `compressed-log-reading`「`.gz` 解压后内容参与搜索统计」及工作区搜索预期不一致。

先红：`cargo test -p loglayer-local workspace_search_` 中 `workspace_search_matches_decompressed_gzip_log_content` 初始失败：目录含 `app.log.gz`（解压后含 `needle in gzip log`），`search_workspace("needle")` 返回 `files: []`（total=0，期望 1 且 line=2）。

## What Changes

- `search_workspace_impl` 对 `.gz` 文件先 `materialize_gzip(&path, Some(workspace_root))` 解压到受管缓存，再按解压内容搜索；结果文件 `path`/`name` 仍为原始 `.gz` 路径，行号与行内容为解压后的文本；损坏/无法解压的 `.gz` 跳过不影响其他文件。
- 增补 `.gz` 工作区搜索测试与“allowed-root 内符号链接不泄漏外部文件内容/目录”回归守卫测试。
- 新增 dev-dependency `flate2`（复用 workspace 已有依赖）用于构造 gzip 测试 fixture。

## Capabilities

### Modified Capabilities

- `workspace-search`：工作区搜索对 `.gz` 文件按解压内容匹配并保留原始路径。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`、`crates/loglayer-local/Cargo.toml`（dev-dependency）
- 无协议/前端变化、不改版本号。
