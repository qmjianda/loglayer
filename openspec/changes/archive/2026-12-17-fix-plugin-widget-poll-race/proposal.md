# Proposal

## Why

`usePluginWidgets` 的 widget 数据轮询存在两个健壮性缺陷：

- `refresh_interval` 仅判断 `<= 0`，`NaN`/`Infinity` 会被当作有效间隔传入 `setInterval`，导致定时器被当作 0/极小间隔高频请求后端；
- 轮询请求无序号/取消保护：慢请求乱序返回时旧响应会覆盖新数据；组件卸载或 role 切换后迟到响应仍写入 state。

## What Changes

- 规范化 widget `refresh_interval`：仅接受有限正数，其余归零；
- 轮询 effect 增加卸载取消标记与每 widget 请求序号，只应用最新且未取消的响应；卸载/切换时清理定时器并忽略迟到错误日志；
- 补充 hook 测试覆盖非有限间隔与乱序响应。

## Capabilities

### Modified Capabilities

- `plugin-widget-lifecycle`（新增）：插件 widget 轮询间隔校验、乱序响应丢弃与卸载清理契约。

## Impact

- 前端：`frontend/src/hooks/usePluginWidgets.ts` 及其测试。
