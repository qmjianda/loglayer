# Proposal

## Why

路径选择器 `RemotePathPicker` 的错误态使用 emoji `⚠️` 作为图标，关闭按钮使用字符 `✕` 作为图标：

- 违反项目“不用 emoji 图标（用 SVG/Lucide）”的 UI 规范；
- 字符 `✕` 与 emoji `⚠️` 在不同平台字体渲染不一致，且 emoji 会被读屏器读出额外名称，影响可访问性与视觉一致性。

## What Changes

- 引入 lucide-react 的 `AlertCircle` 与 `X`，错误态改为 `AlertCircle` 图标 + 纯错误文本；关闭按钮改为 `X` 图标（保留 `aria-label="关闭"` 并补 `type="button"`）。
- 扩展 `RemotePathPicker.test.tsx`：错误态文案可精确匹配且不包含 `⚠️`，关闭按钮内含 SVG 且无文本节点（先红后绿）。

## Capabilities

### Modified Capabilities

- `ui-copy-consistency`：补充路径选择器错误态/关闭按钮矢量图标与可访问名称契约。

## Impact

- 前端：`frontend/src/components/RemotePathPicker.tsx`、`frontend/src/components/RemotePathPicker.test.tsx`。
