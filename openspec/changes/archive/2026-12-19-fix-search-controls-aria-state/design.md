# Design

## Context

WAI-ARIA 要求切换按钮通过 `aria-pressed` 暴露状态，所有非表单提交用途按钮显式 `type="button"`；仅用 `title` 作为名称会让名称包含快捷键后缀且不稳定。`WorkspaceSearchPanel` 已按此实现，本次将 `SearchInput`/`SearchPanel`/`EditorFindWidget` 对齐。

## Decisions

- 开关名称统一为“区分大小写 / 全字匹配 / 使用正则表达式”，与 `SearchInput` 现有 aria-label 及侧栏一致；保留原 `title`（含 Alt 快捷键提示）与全部视觉 class。
- 为 `SearchPanel`/`EditorFindWidget` 图标按钮补充显式 `aria-label`（上一个匹配项、下一个匹配项、关闭查找、清除搜索、搜索历史、删除该搜索历史）；SVG 加 `aria-hidden` 避免冗余朗读。
- 搜索模式按钮以 `aria-pressed={searchMode === 'filter'}` 暴露状态；可访问名称保留可见文字“高亮/过滤”，不添加覆盖可见文字的 aria-label，保持现有 e2e 选择器与读屏名称一致。
- 不改 `WorkspaceSearchPanel` 已有正确语义，仅保持样式/行为不变。

## Risks

- 极低：仅新增 ARIA/button type 属性；现有键盘与点击行为不变，组件测试与 e2e 覆盖。
