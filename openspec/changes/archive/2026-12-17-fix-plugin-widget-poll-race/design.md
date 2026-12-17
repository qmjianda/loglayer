# Design

## Context

`usePluginWidgets` 第二个 effect 为每个 widget 启动 `setInterval`。`normalizeWidgetInfo` 原样保留 `number` 类型（含 `NaN`/`Infinity`/负数），且 `fetchOnce` 无请求序号与卸载保护。

## Decisions

- 在 `normalizeWidgetInfo` 统一清洗 `refresh_interval`（有限且 > 0 才保留，否则 0）；effect 内再做 `Number.isFinite` 防御。
- 每个 widget 维护递增 `requestSeq`；响应返回后仅当 `seq === requestSeq && !cancelled` 才更新状态，最新请求胜出。
- effect cleanup 设置 `cancelled = true` 并清空所有 interval；取消后的 catch 不写日志。
- 不改变正常轮询行为与刷新间隔单位（秒）。

## Risks

- 低风险：仅影响插件 widget 异常/慢网络场景；正常插件行为不变。
