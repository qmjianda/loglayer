# Design

## Context

参见 `proposal.md - Why`。当前运行时主题 Token 位于 `frontend/src/index.css`（`@theme inline` 映射 `--color-theme-*`，明暗变量在 `:root` / `[data-theme="light"]`），日志查看器 Token 位于 `frontend/src/theme.ts`；字体栈与最小字号上限由 `typography.test.ts` 锁定；四个应用级模态框已迁移到 Radix Dialog 并由 `ModalAccessibility.test.tsx` 锁定语义与焦点行为。

## Goals / Non-Goals

**Goals:**
- 在仓库根目录生成符合 Google DESIGN.md 规范的 `DESIGN.md`，同时作为 agent 与开发者的视觉事实来源。
- Token 数值与当前 `frontend/src/index.css` / `frontend/src/theme.ts` 保持一致：深色默认值 + `light` 分组覆盖值、11/12/14px 字号档、4/6/8px 圆角、150/250ms 过渡。
- 记录模态面板可访问性契约（Radix Dialog、`aria-modal`、焦点进入/归还、Escape 关闭）与组件配方。
- 通过 `npx @google/design.md lint DESIGN.md` 校验，目标 0 errors、0 warnings（至少 0 errors）。

**Non-Goals:**
- 不改动前端代码、CSS 变量、测试或构建配置。
- 不把 `@google/design.md` 加入 `package.json` 依赖或 CI 工作流（仅本地 npx 校验）。
- 不为项目生成 Tailwind/DTCG 导出文件。
- 不把 `DESIGN.md` 作为运行时 CSS 来源（运行时仍以 `frontend/src/index.css` 为准，文档与其保持一致）。

## Decisions

1. **使用 YAML front matter 集中声明 Token，正文按规范 10 个章节顺序组织**
   - 理由：官方 linter 要求 `##` 章节采用 canonical 顺序，front matter 的 `colors`/`typography`/`rounded`/`spacing`/`motion`/`components` 可被机器解析与对比度校验；正文提供设计理由与用法。
   - 备选：拆分为 interleaved YAML 多块——可行但单文件 front matter 更易整体校验与维护。采用 front matter。

2. **深色作为基础色彩 Token，浅色覆盖放入 `colors.light` 分组**
   - 理由：产品深色优先；分组 token 扁平化后路径清晰（`colors.light.surface` 等），组件中同时用明暗主题组件配方引用，避免浅色 Token 成为孤立 Token（linter `orphaned-tokens`）。
   - 组件中为浅色主题增加 `*-light` 配方条目引用浅色 Token，保证每个已定义颜色都有用途记录。

3. **颜色命名采用语义/角色而非 Tailwind 色阶**
   - 使用 `background`、`surface-container-*`、`outline*`、`on-surface*`、`primary`、`primary-strong`、`on-primary`、`success`/`warning`/`error`/`info`、`log-*`，与现有 CSS 变量语义一致；避免记录会被后续淘汰的 `blue-600` 等硬编码色阶。
   - 为所有含 `backgroundColor` + `textColor` 的组件配方选择已通过 WCAG AA 的组合（例如 `button-primary` 用 `primary-strong #2563EB` + `on-primary #FFFFFF` = 5.17:1；`log-gutter` 用 `#8A8A8A` 对 `#1E1E1E` = 4.83:1）。

4. **在正文中使用受支持的外部引用指向运行时源码**
   - 如 `@frontend/src/index.css`、`@frontend/src/theme.ts`，方便 agent 从规范跳到实际样式；linter 会校验路径存在。
   - 注意外部引用相对 `DESIGN.md` 目录解析，故路径以 `frontend/` 开头。

5. **通过 npx 运行官方 CLI 校验**
   - `npx -y @google/design.md lint DESIGN.md` 返回 JSON，`lint` 仅在 errors 时退出 1；验收要求 errors=0，并手动检查 warnings/infos 清零或逐项解释。

## Risks / Trade-offs

- [样式继续演进后 DESIGN.md 与 CSS 漂移] → 在正文注明运行时来源并指向 `@frontend/src/index.css`；后续改动设计 Token 时同步更新 DESIGN.md 并结合既有契约测试。
- [浅色 Token 引用组件过多导致组件清单冗长] → 仅增加必要的 `*-light` 配方条目引用所有浅色 Token，保持名称可预测；可接受为文档完整性付出长度。
- [linter 版本升级行为变化] → 当前使用 `@google/design.md@0.5.0`（npx 解析）；记录校验命令到 tasks，后续升级若出现新 rule 再处理。
- [RGBA 透明度颜色在对比度计算中的处理] → `log-highlight` 只作为 `backgroundColor` 使用而不配 `textColor`，避免误触发对比度规则。
