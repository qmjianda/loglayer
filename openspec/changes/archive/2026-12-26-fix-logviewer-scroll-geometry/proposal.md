# Proposal: 日志视图滚动几何与滚动条人体工程学修复

## Why

大文件（22.9M 行）手动测试暴露一组滚动 BUG：

1. 内容层绝对定位 `translateY` 在滚动容器内贡献可滚动溢出，滚动到底时 `scrollHeight` 被撑大，原生拖动可继续过滚；滚轮被 `maxPhysicalScroll` 钳制无法到达同一位置，导致最后一行被裁切、拖动后又出现大片空白。
2. 滚动缩放（30M 虚拟高度）下原生滚动条滑块高度约 0.015px，无法抓取；主流编辑器（VS Code/Monaco、OverlayScrollbars、xterm）均使用自绘滚动条并设最小滑块长度。
3. Overview Ruler 以 `absolute right-0 width:12 z-index:5` 覆盖在 10px 原生纵向滚动条上，且 `::-webkit-scrollbar-corner` 未样式化，右下角出现白块；视觉上像底部状态栏遮挡滚动条。
4. 底部需要可滚到的显式留白（半屏逻辑高度），既提升观感也吸收缩放舍入误差；当前空白来自溢出反馈，不稳定。

## What Changes

- 滚动几何：显式底部留白（半屏逻辑高度）、`virtualTotalHeight` 与逻辑/物理最大滚动范围统一；超长文件缩放映射保持。
- 内容窗口层：滚动容器内的绝对定位层改为随物理 `scrollTop` 平移并裁剪到视口，内部行按逻辑位置平移；不再让变换后的内容贡献 `scrollHeight` 溢出。
- 滚轮边界与裁剪：滚轮逻辑增量统一映射到物理范围，与原生拖动共用同一上限；到底后最后一行完整可见且底部保留空白。
- 纵向滚动条：新增自绘纵向滚动条列，最小滑块 44px，拖动/点击轨道交互，隐藏原生纵向滚动条（Chromium）；Firefox 回退原生滚动条；横向滚动条保持原生并统一主题，corner 主题化。
- Overview Ruler 移入独立列，不再覆盖滚动条；保留图层/书签/滚动位置标记。
- 增加纯函数/组件/Vitest 与 heavy Playwright 回归测试。

## Capabilities

### New Capabilities

- `log-viewer-scroll-ergonomics`: 大文件滚动几何、底部留白、自绘滚动条最小滑块与 Ruler/滚动条布局。

## Impact

- 前端：`frontend/src/utils/viewerGeometry.ts`、`frontend/src/utils/viewportTranslate.ts`、`frontend/src/hooks/useViewerGeometry.ts`、`frontend/src/components/LogViewer.tsx`、新增纵向滚动条组件、`frontend/src/index.css`、相关单测与 `tests/e2e/` heavy 用例。
- 不改变后端 RPC/协议、不新增依赖、不改动其他面板交互。
