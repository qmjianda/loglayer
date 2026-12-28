## ADDED Requirements

### Requirement: 悬停显隐操作控件在键盘聚焦时可见且具备可访问名称

任何仅通过 `opacity-0` 与 `group-hover...:opacity-100` 隐藏、悬停时才显现的可交互操作控件（书签删除、最近文件移除、历史记录删除、搜索历史删除、预设删除等）MUST 同时在键盘 `:focus-visible` 时可见（`focus-visible:opacity-100`），MUST NOT 出现“可 Tab 聚焦但完全透明”的状态；仅图标操作按钮 MUST 具有明确可访问名称（`aria-label` 或等效文本）。仓库 MUST 提供静态契约测试扫描生产源码，发现遗漏即失败。

#### Scenario: 键盘聚焦删除按钮可见

- **WHEN** 用户用键盘 Tab 聚焦书签列表的“删除书签”、最近文件“从最近文件中移除”、历史文件“从历史中删除”、搜索历史“删除该搜索历史”或预设“删除预设”按钮
- **THEN** 按钮不再透明（包含 `focus-visible:opacity-100`），焦点位置可见
- **AND** 仅图标按钮可通过其可访问名称定位（如 `aria-label="删除预设"`）

#### Scenario: 新增悬停显隐控件遗漏焦点可见类导致契约失败

- **WHEN** 生产源码新增同时包含 `opacity-0` 与 `group-hover:opacity-100` 的交互控件但未包含 `focus-visible:opacity-100`
- **THEN** `hoverActionGuard.test.ts` 静态契约测试失败并指出文件与行号
