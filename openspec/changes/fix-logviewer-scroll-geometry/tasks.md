# Tasks: fix-logviewer-scroll-geometry

- [x] 1.1 先写红测：`viewerGeometry.test.ts` 覆盖显式底部留白、缩放映射与底部对齐；新增 `scrollbar.test.ts` 覆盖最小滑块 44px/比例/边界；新增 `VirtualScrollbar.test.tsx` 覆盖轨道点击与拖动回调。
- [x] 1.2 先写红测：`viewportTranslate.test.ts` 适配新分层变换（父层物理 scrollTop + 内层逻辑窗口偏移）。
- [x] 2.1 实现 `computeScrollGeometry` 显式底部留白与统一物理/逻辑范围，移除 `SCROLL_MARGIN`。
- [x] 2.2 实现 `computeScrollbarThumb` 与 `VirtualScrollbar` 组件（44px 最小滑块、拖动、轨道点击、ARIA）。
- [x] 2.3 调整 `LogViewer` 内容层裁剪/变换、右侧 Ruler 独立列、自绘纵向滚动条布局、`index.css` 滚动条与 corner 样式。
- [x] 2.4 更新 `useViewerGeometry` 滚轮边界/几何调用；`viewportTranslate` 新语义。
- [x] 3.1 更新/补充 Vitest，全量 `npm test` 绿。
- [x] 3.2 新增 heavy Playwright 回归：大文件滚轮/拖动到底、最后一行完整可见 + 底部留白、滑块高度≥44px、Ruler 与滚动条不重叠。
- [x] 3.3 运行 tsc/lint/format/build、light E2E、heavy E2E 与冒烟回归。
