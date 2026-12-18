# Tasks

## 1. 验收测试（先红）

- [x] 1.1 RemotePathPicker 错误态精确展示错误文本且不含 `⚠️`，关闭按钮含 SVG 无字符文本（修复前红）。

## 2. 实现

- [x] 2.1 错误态改用 AlertCircle 图标；关闭按钮改用 X 图标 + type=button。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-remote-picker-emoji-icons --strict` 通过并归档。
