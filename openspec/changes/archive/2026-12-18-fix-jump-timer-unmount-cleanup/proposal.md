# Proposal

## Why

`useUIState.handleJumpToLine` 通过 `scrollResetTimerRef` 延迟 150ms 清除 `scrollToIndex`，但未在组件卸载时清理该定时器：跳转后短时间内卸载/重挂载时定时器仍会触发对未挂载组件的 `setState`，且连续操作或测试环境下残留定时器属于资源泄漏。

## What Changes

- `useUIState` 增加卸载 cleanup：清理未触发的 `scrollResetTimerRef` 定时器并置空引用。
- 新增 fake timers 回归测试：跳转后卸载定时器计数归零；正常 150ms 后仍清除滚动信号。

## Capabilities

### Modified Capabilities

- `jump-navigation`：补充跳转滚动重置定时器在卸载时的清理契约。

## Impact

- 前端：`frontend/src/hooks/useUIState.ts`、`useUIState.test.ts`。
