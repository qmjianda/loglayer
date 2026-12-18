# Design

## Context

`useBookmarkLogic` 主 effect 依赖 `[activeFileId, highlightedIndex, ...]` 以便 F2 处理器读取最新高亮行；导航成功会更新 highlightedIndex，导致 effect 重建。原 cleanup 同时清 timer，误取消刚安排的滚动复位；timer 属于 hook 生命周期而非单次监听生命周期。

## Decisions

- timer 清理下沉到独立 `useEffect(() => () => { clearTimeout(...) }, [])`，组件卸载时清理最后一次定时器。
- 主 effect cleanup 仅做 `cancelled` 与 `removeEventListener`；快速连续 F2 仍由处理器内部先 clear 旧 timer 再设新 timer 保证最新目标。
- 保持 `scrollToIndex` 150ms 复位窗口不变；文件切换由 App 既有 effect 重置滚动信号。

## Risks

- 低：仅定时器生命周期归属调整；目标测试、全量 vitest/build 与相关 e2e 验证。
