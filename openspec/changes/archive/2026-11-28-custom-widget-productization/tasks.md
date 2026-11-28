# Tasks

按 ATDD：先写 Vitest/Playwright 验收测试并确认失败，再实现到绿。

## 1. 图层组件

- [x] 1.1 LayersPanel 替换硬编码深色为主题 token；行支持 Enter/Space 选中、F2 重命名、treeitem/aria-selected；按钮添加可访问名称与焦点环。Vitest 覆盖键盘选中/重命名。
- [x] 1.2 DynamicUI 表单统一主题 token；布尔开关可见焦点、数字输入空值/越界处理、多选 `aria-pressed`。Vitest 覆盖关键交互。
- [x] 1.3 ColorPicker 预览改按钮、色板 aria-pressed、HEX 非法提示与 aria-invalid、主题化。Vitest 覆盖新增可访问性与校验。

## 2. 日志浮层与搜索结果

- [x] 2.1 BookmarkPopover 主题化、视口 clamp、dialog 语义、快捷键。Vitest 覆盖 Ctrl+Enter/Escape 与 dialog 语义。
- [x] 2.2 EditorGoToLineWidget 预填当前行并全选、ARIA、错误态、主题化；AppOverlays 传入当前行。Vitest 覆盖预填、校验、Enter/Escape。
- [x] 2.3 JsonTreeView 主题化、键盘展开/折叠、复制值、中文非法 JSON。Vitest 覆盖键盘与复制。
- [x] 2.4 SearchPanel/SearchResultsPanel 调整纵向布局，结果列表改 Virtuoso + 显式分页，修复自动加载全部分页；增加命中高亮、错误态和重试。Vitest mock Virtuoso 验证初始只取第一页；Playwright 验证结果高亮/跳转。

## 3. 文件树

- [x] 3.1 FileTree 主题化、中文加载/空态、tree 语义与 Enter/Space/Arrow 导航。Vitest 覆盖打开与展开/折叠。
- [x] 3.2 FileTree 增加 Radix 右键菜单：打开、复制路径、刷新、关闭文件、从历史移除；UnifiedPanel 透传关闭/历史回调。Vitest 覆盖菜单项与禁用条件。
- [x] 3.3 Playwright 浅色主题验收：图层行/配置表单/取色器、书签浮层、跳转框、JSON 树与文件树均无深色硬编码区域。

## 4. 集成验收

- [x] 4.1 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run test`、`npm run build` 通过。
- [x] 4.2 运行新增 Playwright 与图层、搜索、文件打开、分屏回归，按 spec Scenario 核对。
- [x] 4.3 更新帮助/README 中与自研组件交互相关的说明（文件树右键、搜索结果分页等）。
