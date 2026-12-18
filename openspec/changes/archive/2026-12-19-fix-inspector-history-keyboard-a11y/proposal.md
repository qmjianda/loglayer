# Proposal

## Why

右侧检视台与搜索历史仍有关键交互不可键盘操作：

- `InspectorPanel` 的“图层 / 书签”折叠标题为仅 `onClick` 的 `div`，无按钮角色、焦点、`aria-expanded` 与 Enter/Space；`SectionHeader` 定义在组件内部，每次状态更新重建组件类型导致标题 DOM 重挂载、焦点丢失；
- `InspectorBookmarks` 书签条目为仅 `onClick` 的 `div`，键盘无法跳转到书签；删除按钮缺 `type="button"` 与显式名称；
- `SearchPanel` 搜索历史条目为仅 `onClick` 的 `div`，键盘无法选择历史；删除按钮已声明名称但条目不可聚焦，嵌套按钮事件需要隔离。

先红测试：折叠标题无法按 button 定位、书签条目与搜索历史条目无按钮角色/键盘激活、删除按钮点击未隔离（共 4 例失败）。

## What Changes

- 抽取共享 `handleActivationKey` 到 `utils/keyboard.ts`（Enter/Space + 忽略嵌套子元素冒泡），`UnifiedPanel` 复用，供检视台/书签/搜索历史统一调用。
- `InspectorPanel` 的图层折叠标题改为模块级稳定组件，标题与书签区补 `role="button"`、`tabIndex`、`aria-expanded`、Enter/Space；书签清除按钮改为同级按钮避免嵌套。
- `InspectorBookmarks` 书签条目补按钮角色/焦点/Enter/Space；删除按钮补 `type="button"`、`aria-label`，不触发跳转。
- `SearchPanel` 历史条目补按钮角色/焦点/Enter/Space；删除按钮不触发历史选择。
- 扩展 `utils/keyboard.test.ts`、`InspectorPanel.test.tsx`、`InspectorBookmarks.test.tsx`、`SearchPanel.test.tsx`。

## Capabilities

### Modified Capabilities

- `right-inspector-panel`：检视台折叠标题与书签列表条目的键盘/ARIA 语义。
- `search-history`：搜索历史条目的键盘选择与删除按钮事件隔离。

## Impact

- 前端：`InspectorPanel.tsx`、`InspectorBookmarks.tsx`、`SearchPanel.tsx`、`UnifiedPanel.tsx`、`utils/keyboard.ts` 及对应测试；不改变鼠标操作与布局。
