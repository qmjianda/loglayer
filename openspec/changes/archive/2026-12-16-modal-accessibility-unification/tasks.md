# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/components/ModalAccessibility.test.tsx`：覆盖 SettingsPanel、KeyboardShortcutsPanel、CommandPalette、DebugOverlay 的 `role="dialog"`、`aria-modal` 与可访问名称。
- [x] 1.2 测试初始焦点：快捷键面板聚焦“搜索快捷键”，命令面板聚焦“搜索命令”。
- [x] 1.3 测试 Escape 与关闭按钮触发 `onClose`，以及从触发按钮打开→Escape 关闭后焦点归还。
- [x] 1.4 运行 `npx vitest run frontend/src/components/ModalAccessibility.test.tsx` 确认失败（红）。

## 2. 迁移到 Radix Dialog

- [x] 2.1 `SettingsPanel.tsx` 迁移到 Dialog（Title/Description/Close/Overlay/Content），移除手动 Escape 监听与遮罩点击；验证目标测试与 `SettingsPanel.test.tsx` 通过。
- [x] 2.2 `KeyboardShortcutsPanel.tsx` 迁移到 Dialog，打开时聚焦搜索输入框，移除手动 Escape 监听；验证目标测试与既有面板测试通过。
- [x] 2.3 `CommandPalette.tsx` 迁移到 Dialog，打开时聚焦搜索输入框，保留方向键/回车选择并移除重复 Escape 逻辑；验证既有 CommandPalette 测试通过。
- [x] 2.4 `DebugOverlay.tsx` 迁移到 Dialog，保留刷新与关闭行为并补充可访问名称；验证目标测试通过。
- [x] 2.5 确认四个面板保留原 z-index、尺寸、样式与 `data-testid`，必要处补齐 jsdom 测试环境所需最小 polyfill。

## 3. 全量验证与收尾

- [x] 3.1 运行目标测试（绿）、`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。
- [x] 3.2 运行 `openspec-cn validate modal-accessibility-unification --strict` 并归档变更，更新主规范。

## Workflow follow-up

- 后续处理浅色主题硬编码色收敛与 `DESIGN.md` 固化。
