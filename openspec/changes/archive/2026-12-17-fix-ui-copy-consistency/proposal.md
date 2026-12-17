# Proposal

## Why

- 同一能力在界面中混用“等级/级别”：后端显示名“等级图层”、HelpPanel/FilterBar 历史条目用“等级”，但新建 LEVEL 图层名与过滤条新层显示为“级别”，用户困惑。
- 状态栏混用中英文：`Lines`、`Size:` 与同栏中文标签（行、匹配、就绪）不一致。
- FilterBar 空态实际采用固定高度防跳动，`level-quick-filters` 主规范已同步为固定高度；确认无需改代码，仅记录核对结果。

## What Changes

- 统一等级图层用户可见文案为“等级”：新建 LEVEL 图层默认名由“级别”改为“等级”；HelpPanel/README 中“按级别过滤”改为“按等级过滤”；HelpPanel 中残留“日志级别统计依赖 ripgrep”更新为“等级匹配”。
- 状态栏行数/大小标签改为中文：`100 行`、`大小：1 KB`；同步单测与 e2e 断言。
- 核对 D19：主规格与 FilterBar 测试已一致（固定高度空态），无需修改。
- 补回归测试（StatusBar 中文标签、LEVEL 新建图层名）。

## Capabilities

### Modified Capabilities

- `app-shell-controls`：状态栏文件信息中文文案统一。
- `layer-interaction`：LEVEL 图层默认名称使用统一术语“等级”。

## Impact

- 前端：`StatusBar.tsx`、`useLayerManagement.ts`、`HelpPanel.tsx`、`README.md` 及测试/e2e。
- 无后端逻辑、存储、依赖变更。
