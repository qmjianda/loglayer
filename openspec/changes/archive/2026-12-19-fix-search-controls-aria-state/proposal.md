# Proposal

## Why

搜索/查找控件的选项开关（区分大小写、全字匹配、正则表达式）与图标按钮缺少完整的可访问语义：

- `SearchInput` 三个开关已有 `aria-label`，但未设置 `type="button"` 与 `aria-pressed`，读屏器无法获知开关当前状态；
- `SearchPanel` 与 `EditorFindWidget` 的同类开关仅靠 `title` 提示，无 `aria-pressed` / 显式 `aria-label`，且按钮未声明 `type="button"`；
- `SearchPanel` 的搜索历史删除按钮是纯图标按钮且无任何可访问名称（读屏器只读出“按钮”）；
- 同仓库 `WorkspaceSearchPanel` 的同类开关已设置 `type="button"` 与 `aria-pressed`，控件语义不一致。

先红测试显示：`SearchInput` 开关 `type` 为 null、`aria-pressed` 为 null；`SearchPanel`/`EditorFindWidget` 开关无法按纯名称定位；历史删除按钮无可访问名称。

## What Changes

- 三个搜索组件的选项开关补充 `type="button"`、`aria-pressed` 与显式 `aria-label`，装饰性 SVG 标记 `aria-hidden`.
- `EditorFindWidget` 搜索模式按钮与上一项/下一项/关闭按钮补充 `type="button"`、可访问名称（模式按钮暴露 `aria-pressed`）。
- `SearchPanel` 清除/历史/导航图标按钮补充 `type="button"` 与可访问名称，历史删除按钮补充 `aria-label`/`title`。
- 扩展 `FormAccessibility.test.tsx` 与 `EditorFindWidget.test.tsx` 回归覆盖。

## Capabilities

### Modified Capabilities

- `form-accessible-names`：补充搜索控件的按钮语义、开关状态与图标按钮可访问名称契约。

## Impact

- 前端：`SearchInput.tsx`、`SearchPanel.tsx`、`EditorFindWidget.tsx` 及对应测试；不改变布局、快捷键或搜索行为。
