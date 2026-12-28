# Proposal

## Why

`search_workspace` 目前把每条匹配行的完整解码内容直接放入 RPC 响应（`source.decode_line(bytes)`），没有复用渲染/导出的 10000 字节 UTF-8 截断契约。单条数十 KB/数 MB 的超长日志行（压缩JSON、堆栈、二进制转储）会让 `content` 随原始行长度线性放大响应内存与前端 DOM，并可能超出 WebSocket 帧/界面承受范围；而渲染与导出行已统一按 `line-content-view` 规范截断并追加 `... [truncated]`。

## What Changes

- 核心 `render` 公开共享防线 `clean_and_truncate_line(raw, max_bytes, mark_truncated)` 与常量 `VIEW_LINE_MAX_BYTES = 10_000` / `VIEW_LINE_TRUNCATED_MARKER`：统一移除 CR、行内 LF 转空格、按 UTF-8 字符边界截断并按需追加标记。
- `render::prepare_visible_line_text`、`state::format_view_line` 改为复用该共享函数（删除重复实现/常量）。
- `search_workspace_impl` 的匹配行 `content` 经共享函数按 10000 字节截断并追加 `... [truncated]`，短行与行首 BOM 语义保持不变。
- 先红后绿测试：工作区搜索超长 ASCII/多字节 UTF-8 行截断（短行不变）；共享截断函数契约单测（CRLF/UTF-8 边界/标记开关/空行）。

## Capabilities

### Modified Capabilities

- `workspace-search`：新增「工作区匹配行内容按统一字节上限截断」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/render.rs`
- 宿主：`crates/loglayer-local/src/{state,host}.rs`
- 无协议/前端/README/HelpPanel/版本号/依赖变化；`docs/LAYER_DEV_GUIDE.md` 无需变更。
