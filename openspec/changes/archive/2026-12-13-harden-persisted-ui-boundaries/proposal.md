# Proposal

## Why

搜索历史黑屏修复后，按同一类“外部持久化数据 → 渲染期解引用”的路径继续审计，发现三处同类缺陷：

1. **图层预设不做形状校验**（`useLayerManagement.ts`）：
   `localStorage['loglayer_presets']` 解析结果直接赋给 `LayerPreset[]`。若值为对象/字符串/`null`，`initialPresets.find(...)` 在 effect 中抛错；若无根错误边界，整棵树卸载（黑屏）。若数组中某条缺少 `layers`，应用预设时 `preset.layers.forEach(...)` 抛错；未来渲染预设列表时 `preset.layers.filter(...)` 同样崩溃。
2. **工作区恢复的图层/文件缺少校验**（`useWorkspaceConfig.ts`）：
   `config.files` 未做数组校验，`cf.layers` 直接 `(cf.layers || []).map(...)`；非数组或 `null` 条目会让整个恢复流程 reject，用户丢失全部会话。恢复的图层若缺少 `config`，`InspectorPanel → DynamicForm` 会读取 `config[field.name]` 崩溃。
3. **缺少根级错误边界**（`index.tsx`）：
   现有 `ErrorBoundary` 只包住 `LogViewer`。搜索历史缺陷之所以表现为整页黑屏，就是因为任何外壳/侧栏/effect 异常都会让 React 卸载整棵树，没有恢复界面。

## What Changes

- `useLayerManagement`：加载预设时做边界规范化——非数组回退空列表，丢弃无有效 `id`/`name`/`layers` 的条目，过滤非法图层并为每个图层补 `enabled`/`config` 默认值；localStorage 读写失败不再抛出 effect 异常。`applyPreset` 对 `layers` 再做一次数组兜底。
- `useWorkspaceConfig`：`config.files` 必须为数组；`cf` 与 `cf.layers` 逐项校验，非法文件/图层跳过而不是让整个会话恢复失败；恢复图层统一补 `config: {}`、`enabled`、`isCollapsed`。
- `DynamicForm`：`config` 默认 `{}`，`ui_schema` 非数组时回退空表单，避免任何上游漏校验导致渲染崩溃。
- `index.tsx`：用现有 `ErrorBoundary` 包住整个 `App`，错误文案改为通用“页面组件渲染出错”，保留重试按钮；LogViewer 内部边界保持不变。
- 新增统一持久化入口 `utils/storage.ts`：集中声明 `STORAGE_KEYS`（含唯一所有者注释），统一提供 `readJson/writeJson/removeKey/readString/writeString`，读取失败/存储不可用回退而不抛异常。
- 所有现有 localStorage 访问迁移到该入口；预设删除改由 `useLayerManagement.deletePreset` 独占写入，移除 App 直写。
- ESLint 增加 `no-restricted-globals` / `no-restricted-syntax`，禁止业务代码直接使用 `localStorage` 或 `window.localStorage`。
- `AGENTS.md` 增加“持久化边界规范”，明确单一所有者、unknown 校验、脏数据测试与 e2e 旧数据要求。
- 新增/扩展测试：预设持久化容错、工作区恢复容错、缺 config 的 Inspector 渲染、根级错误边界捕获、storage 工具容错与 key 唯一性。

## Capabilities

### New Capabilities

- `frontend-error-containment`: 应用外壳具备渲染错误隔离与恢复界面。

### Modified Capabilities

- `right-inspector-panel`: 图层预设从持久化数据恢复时容错，坏数据不进入预设列表。
- `workspace-persistence`: 工作区恢复对文件/图层结构做边界校验，单条坏数据不导致整个会话丢失。

## Impact

- 前端：`hooks/useLayerManagement.ts`、`hooks/useWorkspaceConfig.ts`、`components/DynamicUI/DynamicForm.tsx`、`index.tsx`、`components/ErrorBoundary.tsx`（文案）；新增 `utils/storage.ts`，迁移 `useSettings` / `useSearchHistory` / `useRecentFiles` / `constants/colors` / `RemotePathPicker` / `App` 的 localStorage 访问。
- 工程约束：`eslint.config.js` 禁止直接访问 `localStorage`；`AGENTS.md` 增加持久化边界规范。
- 测试：`hooks/useLayerManagement.test.ts`、`hooks/useWorkspaceConfig.restore.test.ts`、`components/InspectorPanel.test.tsx`、新增 `components/ErrorBoundary.test.tsx` / `AppRoot.test.tsx` / `utils/storage.test.ts` / `tests/e2e/test_persistence_resilience.py`。
- 无后端 API、存储 schema 或依赖变化。
