# UI 交互回归对照表（ui-interaction-preservation）

基线命令：

```bash
npm test          # Vitest 组件/规则/状态层 700+ 用例
npm run e2e       # light Playwright E2E（Rust 宿主 + Vite）
npm run e2e -- --heavy   # 1.3GB heavy（需大 fixture 与内存）
```

| 规格场景 | 交互/快捷键 | 回归用例 |
| --- | --- | --- |
| 主工作区与分屏 | 打开文件、左右/上下分屏、切换标签、关闭面板 | `tests/e2e/test_split_preserve_scroll.py`、`tests/e2e/test_multi_panel_search.py`、`test_ui_productization.py` |
| 明暗主题 | 深浅色切换、对比度 | `test_ui_productization.py::test_light_theme_command_palette_contrast`、`test_custom_widgets.py`、`test_file_watch_tail.py` |
| 查找与导航快捷键 | `Ctrl/Cmd+F`、`Enter/Shift+Enter`、`F3/Shift+F3` | `tests/e2e/test_per_tab_find_widget.py`、`tests/e2e/test_search_filter_mode.py`、`useSearch.test.ts`、`EditorFindWidget.test.tsx` |
| 命令面板与分屏快捷键 | `Ctrl/Cmd+Shift+P`、分屏/关闭动作 | `test_ui_productization.py::test_top_bar_command_center_and_split`、`useCommands.test.ts`、`CommandPalette.test.tsx` |
| 书签与诊断快捷键 | `F2/Shift+F2`、`Ctrl+Shift+D` | `tests/e2e/test_bookmark_filter_index.py`、`test_right_inspector_panel.py`、`useBookmarkLogic.test.ts`、`DebugOverlay.test.tsx`、`ModalAccessibility.test.tsx` |
| 非法日志确认与转换 | 合法直开、非法/含 NUL 确认/取消/转换、编码不匹配优先切换、源变化拒绝、派生来源追溯 | `tests/e2e/test_invalid_log_conversion.py`、`test_encoding_ui.py`、`InvalidLogFileDialog.test.tsx`、`bridge_client.invalidLog.test.ts`、`useFileManagement.invalidLog.test.tsx`、`crates/loglayer-core/src/text_validation.rs` 单测、`crates/loglayer-local/src/host.rs` 单测 |
| 大文件滚动与滚动条 | 滚轮/自绘滚动条拖动/轨道点击、底部半屏留白、最小 44px 滑块、Ruler 不遮挡滚动条 | `tests/e2e/test_large_scroll_ergonomics.py`（heavy）、`test_wheel_scroll_scaling.py`、`VirtualScrollbar.test.tsx`、`scrollbar.test.ts`、`viewerGeometry.test.ts` |
| 图层与 JSON 工作流 | 过滤/替换/高亮/行背景/时间/级别/区间/JSON 字段、JSON 树 | `test_json_logs.py`、`test_filter_scroll_reset.py`、`test_analysis_workflow.py`、`InspectorPanel.test.tsx`、`rendering/*.test.ts`、`styleToken.test.ts` |
| 书签/跟随/工作区恢复 | 书签与注释、跟随追加/截断/轮转、恢复会话 | `test_file_watch_tail.py`、`test_cache_reopen_ui.py`、`test_reconnect_recovery.py`、`useWorkspaceConfig.restore.test.ts`、`useBookmarks.test.tsx`、`useFileWatch.test.ts` |
| 导出与搜索 | 导出当前结果、当前文件/工作区搜索 | `test_analysis_workflow.py::test_export_filtered_view_downloads_txt`、`test_multi_panel_search.py`、`WorkspaceSearchPanel.test.tsx`、`bridge_client.test.ts` |
| 设置缓存/并发 | 缓存大小、清空缓存、并发线程数 | `SettingsPanel.test.tsx`、`useSettings.test.tsx`、`test_cache_reopen_ui.py` |
| 诊断与可访问性 | 诊断浮层、键盘焦点、可访问名称 | `ModalAccessibility.test.tsx`、`FormAccessibility.test.tsx`、`test_phase3_observability.py` |
| 持久化脏数据 | localStorage/工作区文档损坏恢复 | `test_persistence_resilience.py`、`useSettings.test.tsx`、`useSearchHistory.test.ts`、`workspaceProjection.test.ts`、Rust `state::persistence_tests::*` |
| 补丁/差异记录 | 书签内容锚点悬空提示（有意增强） | `useBookmarks.test.tsx`、`InspectorBookmarks.test.tsx`、`InspectorBookmarks.tsx` |

执行后把结果/日志摘要归档到验收报告；任何交互回退应使上述套件失败。
