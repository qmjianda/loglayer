# Tasks

## 1. 编写 DESIGN.md

- [x] 1.1 创建根目录 `DESIGN.md` 的 YAML front matter：`version/name/description/colors`（含 `light` 分组）、`typography`、`rounded`、`spacing`、`motion`、`components`。
- [x] 1.2 按 canonical 顺序补齐正文 10 个章节（Overview/Colors/Typography/Layout/Elevation & Depth/Shapes/Motion & Micro-interaction/Voice & Content Strategy/Components/Do's and Don'ts），记录明暗主题、中文回退字体、最小字号、弹窗可访问性与组件配方。
- [x] 1.3 校验文档中的外部引用路径（`frontend/src/index.css`、`frontend/src/theme.ts` 等）均相对仓库根存在，Token 引用均有对应定义。

## 2. 官方 CLI 校验与收尾

- [x] 2.1 运行 `npx -y @google/design.md lint DESIGN.md`，确认退出码 0 且 findings 无 error；仅保留 1 条 token-summary info。
- [x] 2.2 确认本次仅新增 `DESIGN.md` 与 openspec 文档，未新增运行时/依赖改动。
- [x] 2.3 运行 `openspec-cn validate design-system-documentation --strict` 并归档变更。
