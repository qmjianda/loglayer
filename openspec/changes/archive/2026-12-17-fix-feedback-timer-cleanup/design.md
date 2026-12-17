# Design

## Context

两处反馈状态用 `setTimeout(() => setX(default), ms)`，没有保存 timer id：无法在再次触发时取消旧 timer，也无法在 unmount 清理。

## Decisions

- 使用 `useRef<ReturnType<typeof setTimeout> | null>` 保存定时器；触发时若存在先 `clearTimeout`，再设置新 timer；回调内置空 ref。
- `useEffect` 返回 cleanup 清理未触发 timer，避免卸载后 setState。
- 不引入通用 hook/抽象（仅两处，保持最小改动）；不改变展示时长（复制 1500ms、保存 1000ms）。

## Risks

- 低风险：行为仅在连续触发/卸载路径改善，正常首次触发展示时长不变。
