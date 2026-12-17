# Design

## Context

`backend/loglayer/builtin/level.py` 的 `display_name="等级图层"`，HelpPanel/README 描述为“等级图层”，`FilterBar` 历史快速层标签用“等级：”；但 `LAYER_SHORT_NAMES.LEVEL='级别'` 导致新添加的等级图层名为“级别”，过滤条普通层显示“级别：”，且状态栏 `Lines` / `Size:` 与中文界面混排。

## Decisions

- 术语统一为“等级”（与后端 display_name、验证提示“日志等级”、HelpPanel/README 一致）；只改用户可见字符串与默认图层名，不改内部类型 `LEVEL` / 字段 `levels` 或后端语义。
- 状态栏：`Lines` → `行`，`Size:` → `大小：`；保留数字千分位与大小格式化逻辑。
- D19：查看当前 `openspec/specs/level-quick-filters/spec.md` 已明确固定高度空态且 `FilterBar.test.tsx` 断言一致，标记核对通过，不做改动。
- 历史已保存名称为“级别”的图层保持原名（用户数据不迁移），新创建图层/文案统一为“等级”。

## Non-Goals

- 不批量迁移用户已保存图层名称。
- 不改动日志等级匹配/统计/渲染语义。
