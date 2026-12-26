# Proposal

## Why

Rust 宿主虽然已经统一应用 Transform，但丢失了 `line-content-view` 规范中的行内容读取契约：

1. **CRLF 未清理**：`read_physical` 返回的 UTF-8 行以 `\n` 分行，CRLF 文件的每行内容仍带尾部 `\r`；`ReadVisibleLines`、搜索分页与导出都把 `\r` 返回给前端/写进导出文件。
2. **渲染与导出未按 10000 字节截断**：超长行（如 12000 字节）被完整返回/导出，没有 `... [truncated]` 标记；旧规范要求渲染与导出在 10000 字节处截断并追加标记，避免超长行拖垮 DOM/导出。
3. **书签预览按字符而非字节截断**：`read_lines_by_indices` 使用 `chars().take(200)`，100 个中文字符（300 字节）会全部返回，违反“最多读取 200 字节且不追加截断标记”。
4. 各读取路径各自实现 trim/transform，语义容易分叉（搜索分页可见/隐藏分支甚至分别用 `read_physical` 与 `read_physical_trimmed`）。

先红：新增 `export_view::tests::line_content_contract_strips_crlf_truncates_render_and_limits_preview_bytes`，初始失败：渲染行返回完整 12001 字节 `x...x\r`（期望 10000 字节 + `... [truncated]`）。

## What Changes

- 在 `state.rs` 提取统一行视图函数 `format_view_line` / `view_line_text`：移除 `\r`（行内 `\n` 替换为空格）→ 按 UTF-8 字符边界在字节上限处截断（仅渲染/导出追 `... [truncated]`）→ 应用 Transform；常量 `RENDER_LINE_MAX_BYTES=10_000`、`PREVIEW_LINE_MAX_BYTES=200`。
- 渲染路径 `Session::read_visible_lines`（保留无过滤窗口的顺序读取）、搜索分页 `search_results_page`、书签预览 `read_lines_by_indices` 及导出 `ExportSnapshot::rows_window` 全部复用同一函数，保证 Transform/CRLF/截断语义一致。

## Capabilities

### Modified Capabilities

- `line-content-view`：原生宿主渲染、搜索分页、预览与导出行内容统一：不含 CR/LF、渲染/导出 10000 字节截断并追标记、预览最多 200 字节不追标记、所有路径应用 Transform。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/export_view.rs`
- 协议/前端无变化、不改版本号。
