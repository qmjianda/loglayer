# Proposal

## Why

设计系统审计发现前端非测试源码中存在 179 处小于 12px 的硬编码字号（8px 3 处、9px 47 处、10px 92 处、11px 37 处），中文标签在高分屏与普通屏上普遍过小难读；全局字体栈也缺少中文专用回退字体。完成 Token 与对比度基础修复后，下一步需要提升最小可读字号并补齐中文排版字体栈。

## What Changes

- 将前端源码中 8/9/10px 的任意字号工具类提升到 11px，原有 11px 提升到 12px，消除小于 11px 的文字。
- 在全局 `body/html` 字体栈中补充 `PingFang SC`、`Microsoft YaHei`、`Noto Sans SC` 等中文字体回退。
- 新增排版契约单元测试，防止后续新增小于 11px 的硬编码字号并锁定中文回退字体。

## Capabilities

### New Capabilities

- `design-system-typography`: 前端最小可读字号与中文界面字体栈契约。

### Modified Capabilities

（无）

## Impact

- 样式：`frontend/src/index.css`
- 组件：前端非测试 `.ts/.tsx` 中 `text-[8px]`/`text-[9px]`/`text-[10px]`/`text-[11px]` 工具类
- 测试：新增 `frontend/src/styles/typography.test.ts`
- 无后端/API/依赖变更；不改变日志查看器用户自定义字号逻辑
