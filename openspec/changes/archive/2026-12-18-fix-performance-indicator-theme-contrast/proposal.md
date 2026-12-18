# Proposal

## Why

调试模式（`settings.debugMode`）下日志视图右下角的性能指示器使用硬编码白色叠加类（`bg-white/10`、`border-white/5`、`text-white/70`、`text-white/30`）：在浅色主题（日志背景接近白色）中几乎完全不可见，FPS/内存/缓存数值失去可读性，不符合明暗主题对比度要求。同类问题还有书签列表行 hover 使用 `hover:bg-white/5` 在浅色背景下无反馈。

## What Changes

- `PerformanceIndicator` 改为语义主题 token：`bg-theme-elevated/90`、`border-theme-subtle`、`text-theme-primary`/`text-theme-secondary`/`text-theme-muted`，低帧率/高内存保留 `text-theme-danger`、正常 FPS 保留 `text-theme-success`。
- `InspectorBookmarks` 行 hover 背景改 `hover:bg-theme-hover`。
- 新增 `PerformanceIndicator.test.tsx` 防回归断言（使用语义主题类、不包含硬编码 `*-white/` 类，数值正常渲染）。

## Capabilities

### Modified Capabilities

- `theme-token-convergence`：补充调试性能指示器与书签行 hover 的明暗主题语义 token 契约。

## Impact

- 前端：`frontend/src/components/PerformanceIndicator.tsx`、`frontend/src/components/InspectorBookmarks.tsx`、`frontend/src/components/PerformanceIndicator.test.tsx`。
