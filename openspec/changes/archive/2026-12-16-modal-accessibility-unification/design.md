# Design

## Context

参见 `proposal.md - Why`。项目已依赖 `@radix-ui/react-dialog@^1.1.15` 但尚未使用；四个应用级模态组件各自实现固定遮罩、居中面板与关闭逻辑。`SettingsPanel`、`KeyboardShortcutsPanel` 仅监听全局 Escape；`CommandPalette` 监听输入框按键；`DebugOverlay` 仅靠遮罩/按钮关闭。它们均无焦点陷阱、初始焦点策略不统一、关闭后焦点无法保证归还。

## Goals / Non-Goals

**Goals:**
- 四个面板复用 Radix Dialog，获得 `role="dialog"`、`aria-modal`、Portal、焦点陷阱、Escape/遮罩关闭与焦点归还。
- 保留现有视觉样式、层级（z-index 100）、尺寸、`data-testid` 与交互行为。
- 快捷键与命令面板打开时焦点落在搜索输入框，提升键盘效率。
- 自动化测试覆盖语义、初始焦点、Escape 与关闭按钮，并包含焦点归还场景。

**Non-Goals:**
- 不改 `RemotePathPicker`、`BookmarkPopover` 等其他弹出层。
- 不重做面板布局、视觉样式或快捷键系统。
- 不手写自定义焦点陷阱或引入新的模态库；直接复用已有 Radix Dialog。

## Decisions

1. **每个组件直接使用 `@radix-ui/react-dialog` 组合式 API**
   - 理由：四个面板头部结构不同（图标+副标题、未保存提示、动作按钮等），直接组合 `Dialog.Title` / `Dialog.Description` / `Dialog.Close` 可在保留结构的同时满足可访问名称；无需为差异较大的内容设计抽象包装组件。
   - 备选：自研通用 `Modal` 包装（需转发/渲染 prop、易过度抽象）；自写 focus trap（重复造轮子且难覆盖 aria-hidden/FocusScope 细节）。均放弃。

2. **居中定位由 `Dialog.Content` 直接用 fixed 居中类承担**
   - 原实现用 overlay `flex items-center justify-center` 包裹面板；Radix Portal 中 Overlay 与 Content 为兄弟节点，因此将 `left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2` 放在 Content 上，保持原尺寸与 `max-w` / `max-h` 约束。
   - `Dialog.Overlay` 保留原遮罩颜色；移除手写 `onClick` / `stopPropagation` 与 window Escape effect，统一由 Radix DismissableLayer/FocusScope 处理，避免双触发。

3. **初始焦点与焦点归还策略**
   - `KeyboardShortcutsPanel` 与 `CommandPalette` 给搜索输入框加 ref，在 `Dialog.Content` 的 `onOpenAutoFocus` 中 `preventDefault()` 后 `focus()`，覆盖 FocusScope 默认聚焦首元素，保证“打开即可输入”。
   - `SettingsPanel` / `DebugOverlay` 使用 Radix 默认焦点行为（聚焦对话框内首个可聚焦元素/内容），不强制指定。
   - 因弹窗由全局状态/快捷键控制且未使用 `Dialog.Trigger`，Radix 默认 `onCloseAutoFocus` 只聚焦 `triggerRef`（为空），因此新增 `useDialogFocusReturn` 小 hook：`onOpenAutoFocus` 时记录 `document.activeElement`，`onCloseAutoFocus` 时 `preventDefault()` 并归还焦点到已连接的触发元素。

4. **可访问名称与描述**
   - 可见标题用 `Dialog.Title asChild` 包裹现有 `h2`，保持样式与文本。
   - `SettingsPanel`、`CommandPalette`、`DebugOverlay` 增加 `sr-only` 的 `Dialog.Description`；`KeyboardShortcutsPanel` 使用现有副标题作为 `Dialog.Description`。

5. **测试方式**
   - 新增 `ModalAccessibility.test.tsx`，通过 Testing Library 查询 `dialog` 角色与名称、断言 `aria-modal="true"`、初始焦点、Escape/关闭按钮回调；用受控 wrapper 验证关闭后焦点归还到触发按钮。
   - 若 jsdom 下 Radix FocusScope 焦点归还表现异常，优先确认 `waitFor` 与 Portal cleanup；不为此降级验收要求。

## Risks / Trade-offs

- [迁移到 Portal 后挂载节点变化影响既有测试查询] → 现有测试均通过 `screen`（document.body）查询，不依赖组件树层级；保留 `data-testid` 与文本。
- [Radix Dialog 在 jsdom 中依赖 `ResizeObserver`/pointer 事件] → 先写验收测试运行验证；必要时只在测试环境补最小 polyfill，不修改生产行为。
- [Escape 既由 Radix 监听又保留旧 input 处理会双调用 onClose] → 删除手写 Escape 分支与 window 监听，仅保留 Radix 路径。
- [移除手写遮罩 onClick 后点击遮罩失效] → Radix DismissableLayer 默认 `pointerDownOutside` 关闭；用测试/手动验证确认。

## Migration Plan

1. 新增验收测试并运行确认失败（红）。
2. 依次迁移 SettingsPanel、KeyboardShortcutsPanel、CommandPalette、DebugOverlay。
3. 目标测试通过后运行既有相关测试与全量前端测试、类型检查、lint、格式检查与构建。
4. 回滚简单：四组件改动相互独立，可按组件撤回。
