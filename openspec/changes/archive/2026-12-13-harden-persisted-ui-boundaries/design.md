# Design

## Context

三处缺陷共享同一模式：外部数据（localStorage / 工作区持久化）未经形状校验进入 React state，随后在 effect 或渲染期被当作确定类型解引用。搜索历史的崩溃证明该模式会造成整页黑屏，因此按“读取边界规范化 + 外壳错误隔离”两层处理。

## Goals / Non-Goals

**Goals:**

- 坏预设、坏工作区数据不会抛错或导致会话整体丢失。
- 任何单条坏图层不会阻塞其他文件/图层恢复，也不会让 Inspector 渲染崩溃。
- 未预期的渲染异常显示可恢复界面，而不是整页空白。
- 每个边界都有回归测试。

**Non-Goals:**

- 不引入通用 schema 校验库（如 zod），保持零新增依赖。
- 不迁移已有持久化数据格式；只在读取时规范化。
- 不改变预设合并语义、工作区恢复顺序或日志渲染性能路径。

## Decisions

### 1. 读取边界规范化，而不是渲染处到处 `?.`

- 预设：`normalizePresets(raw)` 只接受对象数组；条目必须有非空字符串 `id`/`name` 和数组 `layers`；图层必须有非空 `id`/`name`/`type`。过滤后仍保留空 `layers` 的合法预设。
- 工作区：`config.files` 必须为数组；单个文件条目必须是对象且 `path` 为非空字符串（否则跳过）；`layers` 非数组视为空；单个图层校验 `id`/`name`/`type` 后补默认字段。
- DynamicForm：`config` 默认 `{}`、`ui_schema` 非数组回退 `[]`，作为最后一道防线。

备选方案：

- 仅在组件里加可选链：能避免单个崩溃，但坏数据仍留在 state，事件处理器与后续组件继续踩坑。
- 引入 zod：更系统，但为 3 个边界新增依赖与 schema 维护成本，不符合当前项目“零新增依赖”约束。

### 2. 局部坏条目只丢弃自身

工作区恢复不再因单个 `cf.layers` 非数组或 `null` 图层而整体 reject。丢弃坏条目、保留其余文件，避免“一条坏数据导致 11 个文件全部消失”。

### 3. 根级 ErrorBoundary

在 `index.tsx` 的 `createRoot(...).render` 外层包 `ErrorBoundary`，与 `StrictMode` 同级。`ErrorBoundary` 默认文案从“LogViewer 组件发生错误”改为通用“页面组件渲染出错”；LogViewer 内部仍使用自己的边界，互不替代。

测试用 `AppRoot` 组件承载 `StrictMode + ErrorBoundary + App`，`vi.mock('./App')` 抛错后断言错误界面出现，避免测试直接执行 `index.tsx` 的挂载副作用。

### 4. 统一持久化入口 + 机械约束

新增 `utils/storage.ts` 作为唯一允许直接访问 `localStorage` 的模块：

- `STORAGE_KEYS` 集中声明所有 key 并注释所有者模块；测试断言 key 唯一。
- `readJson(key, normalize, fallback)` 把解析结果视为 unknown，normalize 抛错/JSON 损坏/存储不可用都回退 fallback。
- 现有业务模块全部迁移到该入口；预设删除从 App 收回 `useLayerManagement.deletePreset`，保证一个 key 只有一个写入方。
- ESLint 对业务代码禁止裸 `localStorage` / `window.localStorage`，把“绕过边界”变成 lint error 而不是依赖 code review 记忆。
- `AGENTS.md` 固化为规范，要求每个持久化读取点覆盖脏数据测试，并明确 e2e 空 profile 无法覆盖跨会话格式问题。
- `tsconfig.json` 开启 `strict`（此前缺失，导致大量 `null/undefined` 解引用只能运行时暴露）。同步修复 20 处历史错误：字段重复展开、可选回调、隐式 any、可选 ref、`activePanelId` 空值守卫等，不改变既有行为。

备选方案：

- 仅靠文档约定：成本最低，但新代码仍可能绕过；lint 规则把约束自动化。
- 引入 zod 做运行时 schema：统一但增加依赖与迁移成本；当前手写 normalizer 已足够覆盖 6 个 key。

## Risks / Trade-offs

- [过滤坏预设会让用户丢失该条预设] → 只丢弃无法安全应用的数据，其余预设与默认预设保留；比整页崩溃可接受。
- [工作区跳过坏文件条目] → 该文件不再自动恢复，但其他文件不受影响；用户仍可从历史/文件树重新打开。
- [根级 ErrorBoundary 会掩盖开发期错误] → 开发环境仍输出 `console.error` 栈；生产环境提供重试按钮与错误消息。

## Migration Plan

无需用户操作。读取时自动丢弃/修正坏数据，不改变存储 key 或格式。

## Open Questions

无。
