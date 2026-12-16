# Proposal

## Why

设计系统语义 Token 迁移后，3 个既有 e2e 失败：两处 e2e 选择器仍断言旧调色板类（`text-amber-500` / `text-green-400`），以及浅色主题切换瞬间命令面板继承 body 的 `color` 过渡中间值导致对比度断言失败。功能实现已经是语义 Token，但模态框根节点缺少显式 `text-theme-primary` 基础文字色，e2e 选择器也未同步更新。

## What Changes

- 将 `tests/e2e/test_bookmark_filter_index.py` 中书签列表选择器从 `span.text-amber-500` 改为语义类 `span.text-theme-warning`。
- 将 `tests/e2e/test_right_inspector_panel.py` 中复制成功反馈选择器从 `.text-green-400` 改为 `.text-theme-success`。
- 为 `CommandPalette`、`KeyboardShortcutsPanel`、`SettingsPanel`、`DebugOverlay` 的 `Dialog.Content` 根节点补充 `text-theme-primary`，使模态框文字颜色直接由语义 Token 决定，不再受 body 颜色过渡中间值影响。

## Capabilities

本次为既有语义 Token/模态可访问性行为的测试对齐与样式一致性修复，不改变对外能力契约（`skip_specs: true`）。

## Impact

- 前端：四个模态组件的 `Dialog.Content` 根节点 class。
- 测试：两个 e2e 测试选择器与注释。
- 不影响 API、数据格式或依赖。
