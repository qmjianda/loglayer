# Proposal

## Why

行背景图层（ROWTINT）的后端 schema 提供 `opacity`（默认 20，滑杆 5–50），但渲染迁到前端后，`ROWTINT` 渲染器直接返回 `backgroundColor: color`，忽略 `config.opacity`。用户看到的是 100% 纯色整行背景，拖动不透明度滑杆完全无效，在明暗主题下都可能影响文字对比度。

## What Changes

- `ROWTINT` 前端渲染器读取 `opacity`（缺省按 schema 默认 20），把 `#rgb`/`#rrggbb` 转为带 alpha 的 `rgba(...)` 行背景。
- 兼容数字与数字字符串，夹取 0–100；非 hex 颜色保留原色，不丢失行样式；空查询/不匹配仍返回空 rowStyle。
- 更新渲染器单测覆盖默认/显式/非法 opacity 与非 hex 容错。

## Capabilities

### New Capabilities

- `row-tint-rendering`: 行背景图层的匹配与不透明度渲染语义。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/rendering/registry.ts`、`frontend/src/rendering/registry.test.ts`
- 文档/规范：本变更归档后生成 `openspec/specs/row-tint-rendering/spec.md`
