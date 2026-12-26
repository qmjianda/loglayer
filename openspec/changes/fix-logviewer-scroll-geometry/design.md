# Design: 日志视图滚动几何与滚动条人体工程学

## 决策

### D1 显式底部留白

- `BOTTOM_BLANK_RATIO = 0.5`：可滚动文件（`realTotalHeight > viewportHeight`）底部追加 `round(viewportHeight * 0.5)` 逻辑像素留白；短文件不追加留白也不产生滚动条。
- `logicalTotalHeight = realTotalHeight + bottomBlank`；`maxLogicalScroll = logicalTotalHeight - viewportHeight`。
- 缩放模式下 `physicalContentHeight = MAX_SCROLL_HEIGHT`；物理留白按同一缩放比例映射：`physicalBottomBlank = bottomBlank * MAX_SCROLL_HEIGHT / realTotalHeight`；`virtualTotalHeight = physicalContentHeight + physicalBottomBlank`；`maxPhysicalScroll = virtualTotalHeight - viewportHeight`。
- 到底时最后一行底边位于视口底部上方 `bottomBlank`，留白由 spacer 高度产生而不是内容溢出。
- 舍入误差（1–2px 物理）乘缩放比后最多十几像素逻辑误差，远小于半屏留白，不再裁切文字。

### D2 内容窗口不贡献滚动溢出

- 外层绝对定位视口层：`height = viewportHeight`、`width = max-content`、`minWidth = 100%`、`overflow = hidden`、`transform: translateY(scrollTop px)`；所有行内容被裁剪在视口高度内，且层在内容坐标系中始终位于 `[scrollTop, scrollTop + viewportHeight] ⊆ [0, virtualTotalHeight]`。
- 内层行容器：`transform: translateY(windowStart*lineHeight - logicalScrollTop px)`，屏幕位置 = `windowStart*lineHeight - logicalScrollTop`（稳定后），保持连续平滑滚动。
- 横向宽度由 `max-content` 内容行撑开，保留横向滚动能力。

### D3 滚轮与原生边界一致

- 滚轮处理器使用 `maxPhysicalScroll` / `maxLogicalScroll` 映射逻辑增量，clamp 到 `maxPhysicalScroll`；内容层不再改变 `scrollHeight`，原生拖动无法超过同一上限。
- 非缩放文件继续走浏览器原生滚轮；底部留白包含在 spacer 中。

### D4 自绘纵向滚动条（参考 VS Code `ScrollbarState` 与 OverlayScrollbars）

- 最小滑块长度 `MIN_SCROLLBAR_THUMB = 44px`（VS Code 20px、OverlayScrollbars 33px 之上的舒适取值），命中区宽 14px 轨道，视觉滑块 10px 居中。
- `computeScrollbarThumb(trackSize, visibleSize, scrollSize, scrollPosition, minThumb)`：
  - `needed = scrollSize > visibleSize`
  - `thumbSize = min(trackSize, max(minThumb, round(trackSize * visibleSize / scrollSize)))`
  - `travel = trackSize - thumbSize`
  - `ratio = travel / (scrollSize - visibleSize)`
  - `thumbPos = clamp(round(scrollPosition * ratio), 0, travel)`
- 拖动：pointer capture，`nextScroll = startScroll + deltaY / ratio`；轨道点击：滑块中心移至点击位置并换算出 scrollTop。
- 响应式布局：右侧独立列（Ruler 12px + 滚动条 14px），滚动容器 `flex-1 min-w-0`；滚动条与 Ruler 高度取 `viewportHeight`，不与原生横向滚动条重叠。
- Overview Ruler 仅在存在图层分布或书签标记时渲染（12px 独立列），并移除其自带的滚动位置指示框，避免无标记时与自绘滚动条并列成“两个进度条”。
- Chromium/WebKit 通过 `::-webkit-scrollbar { width: 0; height: 10px }` 隐藏原生纵向、保留原生横向；自绘纵向滚动条在 `@supports selector(::-webkit-scrollbar)` 下显示，其他浏览器回退原生滚动条（Ruler 列仍独立，不遮挡）。
- 全局补 `::-webkit-scrollbar-corner { background: var(--bg-primary); }`。

### D5 选型说明

- 调研 VS Code/Monaco（`ScrollbarState.MINIMUM_SLIDER_SIZE=20`）、OverlayScrollbars（MIT，`--os-handle-min-size:33px`、命中区 offset 4px）、CodeMirror 6（`MaxDOMHeight=7e6` 压缩 + 原生滚动条）、WCAG 2.2（24px 最小 / 44px 增强目标）。
- 不引入 OverlayScrollbars 依赖：其包装 DOM/viewport 结构会影响现有 `[data-logviewer]` refs、虚拟行缓存与滚动性能测试；采用 VS Code 同款状态公式实现轻量组件（约 130 行），无新依赖。

## 风险与验证

- 风险：横向滚动渲染开销、过滤后 scrollHeight 收敛、watch 跟随、跳转行/书签、选择复制。保留原生滚动容器与 DOM 行结构；横向滚动不写入 React state。
- 测试：`viewerGeometry.test.ts`、`scrollbar.test.ts`、`VirtualScrollbar.test.tsx`、`viewportTranslate.test.ts`；heavy E2E 验证 22.9M 行底部无裁切、留白稳定、滚轮与拖动同边界、最小滑块 44px、Ruler/滚动条不重叠。
