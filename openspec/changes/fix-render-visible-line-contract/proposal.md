# Proposal

## Why

`line-content-view` 要求渲染/搜索分页/预览/导出共享统一行内容语义：移除 `\r`、行内 `\n` 替换空格、渲染与导出在 10000 字节按 UTF-8 边界截断并追加 `... [truncated]`、再应用 Transform。

原生核心公开 API `render_visible_rows`（`crates/loglayer-core/src/render.rs`）直接 `source.read_physical(physical)` 后仅做 Transform，绕过 CR 清理与 10000 字节截断：对 11000 字节后含 `ERROR` 的长行仍返回 `start=11001` 的渲染段（宿主 RPC 截断后文本仅 10000 字节，段偏移越界），CRLF 行文本含 `\r` 可被正则 `\r` 匹配；与 `Session::read_visible_lines`/导出路径不一致。

先红：新增 `render::tests::visible_window_render_matches_unified_crlf_and_truncation_contract`；初始长行 `11000 x + " ERROR\r\n"` 使用 HIGHLIGHT ERROR 得到段 `start=11001`（期望空），CRLF 行 regex `\r` 亦产生段（期望空）。

## What Changes

- 在 `render.rs` 新增 `prepare_visible_line_text`：与宿主契约一致地移除 `\r`、`\n` 转空格、按 10000 字节字符边界截断并追加 `... [truncated]`，再应用 Transform。
- `render_visible_rows` 改用该函数后再计算渲染段，保证核心渲染 API 与 `ReadVisibleLines`/导出对同一行输出一致偏移。
- 新增核心测试覆盖超长行截断（段不得超出截断文本）与 CRLF 清洗（`\r` 不再被匹配）。

## Capabilities

### Modified Capabilities

- `line-content-view`：核心 `render_visible_rows` 与宿主渲染/导出共享 CRLF 清洗、10000 字节截断与 Transform 语义。

## Impact

- 核心引擎：`crates/loglayer-core/src/render.rs`
- 无协议/前端变化、不改版本号。
