# Proposal

## Why

设计规范要求可点击元素使用 `cursor: pointer`，但大量 `<button>`（侧栏视图切换、状态栏设置/快捷键、书签浮层、查找条按钮等）未显式添加 `cursor-pointer`，Tailwind v4 preflight 也不设置按钮指针光标，桌面浏览器下显示默认箭头，用户可感知交互反馈不一致。

## What Changes

- 在 `frontend/src/index.css` 增加全局交互基础规则：可点击 `button`/`role=button` 默认 `cursor: pointer`，禁用态 `not-allowed`。
- 新增设计系统 CSS 契约单测与 e2e 计算样式断言（侧栏导航按钮 cursor 必须为 pointer）。
- 同步 OpenSpec `design-system-foundation` 规范。

## Capabilities

### Modified Capabilities

- `design-system-foundation`：补充可点击控件指针光标与禁用态契约。

## Impact

- 前端：`frontend/src/index.css`、`frontend/src/styles/designSystem.test.ts`、`tests/e2e/test_ui_productization.py`。
