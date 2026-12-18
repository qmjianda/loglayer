# Design

## Context

`scrollResetTimerRef` 在每次 `handleJumpToLine` 前会清理上一跳定时器，但组件卸载没有 cleanup；`useBookmarkLogic` 等同类 150ms 滚动重置逻辑已有卸载清理，`useUIState` 遗漏。

## Decisions

- 在 `useUIState` 中使用 `useEffect(() => () => clearTimeout(...), [])` 卸载清理，并置 `scrollResetTimerRef.current = null`。
- 保持 150ms 延迟与“快速连续跳转先清旧定时器”的既有语义不变。
- 使用 Vitest fake timers 断言 `vi.getTimerCount()`，不依赖实现细节 spy。

## Risks

- 低风险：仅卸载清理未触发定时器，正常跳转行为不变。
