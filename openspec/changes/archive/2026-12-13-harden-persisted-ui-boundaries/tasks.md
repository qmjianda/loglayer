# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useLayerManagement.test.ts`：非数组预设不崩溃并回退默认预设；缺 `layers` 的预设被丢弃；预设内 `null`/缺 `type` 的图层被过滤。
- [x] 1.2 `useWorkspaceConfig.restore.test.ts`：`files` 非数组不抛错；非法图层被跳过；缺 `config` 的图层恢复为 `{}`。
- [x] 1.3 `InspectorPanel.test.tsx`：选中缺 `config` 的图层时配置表单正常渲染。
- [x] 1.4 新增 `AppRoot.test.tsx`：App 渲染抛错时显示根错误界面。
- [x] 1.5 运行上述测试确认失败（红）。

## 2. 预设读取容错

- [x] 2.1 `useLayerManagement.ts`：新增预设/图层规范化函数，加载时过滤坏数据并补齐默认字段；localStorage 读写包 try/catch。
- [x] 2.2 `applyPreset` 对 `preset.layers` 非数组做兜底。

## 3. 工作区恢复容错

- [x] 3.1 `useWorkspaceConfig.ts`：校验 `config.files` 为数组；跳过非法文件条目；规范化恢复图层（过滤非法项、补 `config`/`enabled`/`isCollapsed`）。

## 4. 渲染兜底

- [x] 4.1 `DynamicForm.tsx`：`config` 默认 `{}`，`ui_schema` 非数组回退 `[]`。
- [x] 4.2 新增 `AppRoot.tsx` 承载 `StrictMode + ErrorBoundary + App`；`index.tsx` 渲染 `AppRoot`。
- [x] 4.3 `ErrorBoundary.tsx` 默认文案改为通用“页面组件渲染出错”。

## 5. 防止再发生（预防措施）

- [x] 5.1 新增 `frontend/src/utils/storage.ts`：`STORAGE_KEYS` 集中登记（含所有者注释）+ `readJson/writeJson/removeKey/readString/writeString` 安全回退。
- [x] 5.2 迁移所有业务 localStorage 访问到该入口；预设删除改用 `useLayerManagement.deletePreset`，消除 App 第二写入方。
- [x] 5.3 `eslint.config.js` 禁止业务代码直接使用 `localStorage` / `window.localStorage`（storage 模块与测试除外）。
- [x] 5.4 `AGENTS.md` 增加“持久化边界规范”（单一所有者、unknown 校验、脏数据测试、e2e 旧数据要求）。
- [x] 5.5 新增 `utils/storage.test.ts`：key 唯一性、缺失/非法 JSON/normalize 抛错/存储不可用回退、写入读回。
- [x] 5.6 `tsconfig.json` 开启 `strict`，修复 20 处历史类型错误（不改变行为），让可选/空值解引用在编译期暴露。
- [x] 5.7 新增 `tests/e2e/test_persistence_resilience.py`：预置旧版搜索历史、非数组预设与非法设置，刷新后断言不黑屏且数据被迁移/回退。
- [x] 5.8 在 e2e 环境跑通 5.7：`LOGLAYER_E2E_REUSE=1 pytest tests/e2e/test_persistence_resilience.py -m e2e` 通过（复用 Vite 3000 + Windows backend 12345）。

## 6. 验证

- [x] 6.1 定向 vitest（预设/工作区/Inspector/ErrorBoundary/storage）
- [x] 6.2 全量 `npx vitest run`（66 文件 / 349 测试通过）
- [x] 6.3 `npx tsc --noEmit`（strict）
- [x] 6.4 `npm run lint`、`npm run format:check`
- [x] 6.5 `npm run build`
- [x] 6.6 `openspec-cn validate 2026-12-13-harden-persisted-ui-boundaries --strict`
- [x] 6.7 e2e 脏数据回归用例通过（复用 Vite + backend，避免重启）
- [x] 6.8 轻量 e2e 全量：58 passed, 5 deselected（干净 WSL backend + Vite；Windows backend 因 `/tmp` 路径不可达不能用于 WSL e2e）
