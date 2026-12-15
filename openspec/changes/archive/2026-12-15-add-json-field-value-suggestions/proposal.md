# Proposal

## Why

右侧面板已展示 JSON 采样字段并支持点击生成过滤/高亮图层，但用户仍需手填匹配值。对结构化日志（level/env/status/user.id 等）而言，字段值往往重复且集中在少量枚举值上；采样并展示高频候选值可以让用户一键生成 `equals` 过滤，减少输入与拼写错误，显著提升 JSON 日志分析效率。

## What Changes

- 后端 JSON Lines 采样在现有前 200 个非空行、最多 40 个字段路径基础上，为每个字段收集最多 5 个高频标量值（字符串/数值/布尔/null），跳过空字符串、超长值（>80 字符）与对象/数组；返回 `field_values`。
- `jsonFieldValues: Record<string, string[]>` 随会话元数据通过 `fileLoaded` 信号与 `/api/file_info` 下发；编码切换/文件替换时随 JSON 元数据一起重检；前端 `FileData` 合并该字段。
- `InspectorJsonFields` 为有候选值的字段增加展开按钮，展开后展示值按钮；点击值生成 `JSON_FIELD` 图层 `{field, operator: 'equals', value}`；无候选值/未提供回调时不显示展开按钮。
- 更新 README 中英文与 HelpPanel 说明；补充后端/集成/前端组件/hook/e2e 测试。

## Capabilities

### New Capabilities

- `json-field-value-suggestions`: JSON Lines 字段候选值采样、元数据下发与一键 equals 过滤入口。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/json_logs.py`、`bridge/session.py`、`bridge/file_bridge.py`
- 前端：`hooks/useBridge.ts`、`hooks/useFileManagement.ts`、`components/InspectorJsonFields.tsx`、`components/InspectorPanel.tsx` 及对应测试
- 文档：`README.md`、`HelpPanel.tsx`
