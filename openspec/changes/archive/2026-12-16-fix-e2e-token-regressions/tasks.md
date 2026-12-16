# Tasks

## 1. 修复与验证

- [x] 1.1 更新 `tests/e2e/test_bookmark_filter_index.py` 书签列表选择器为 `span.text-theme-warning`。
- [x] 1.2 更新 `tests/e2e/test_right_inspector_panel.py` 复制成功反馈选择器为 `.text-theme-success` 并同步注释。
- [x] 1.3 为 `CommandPalette.tsx`、`KeyboardShortcutsPanel.tsx`、`SettingsPanel.tsx`、`DebugOverlay.tsx` 的 `Dialog.Content` 根节点添加 `text-theme-primary`。
- [x] 1.4 运行三个失败 e2e 用例确认通过：`test_bookmark_filter_index.py`、`test_right_inspector_panel.py::test_inspector_summary_fields`、`test_ui_productization.py::test_light_theme_command_palette_contrast`。

## Workflow follow-up

- 复跑 light e2e 全量通过后归档本变更与本次新增的其余变更。
