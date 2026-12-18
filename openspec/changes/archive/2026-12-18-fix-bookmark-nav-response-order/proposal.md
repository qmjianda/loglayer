# Proposal

## Why

`useBookmarkLogic` 的 F2/Shift+F2 书签导航会等待 `getNearestBookmarkIndex` 返回后更新滚动/高亮；缺少请求序号保护：

- 快速连续按 F2 后马上按 Shift+F2（或反向）时，若前一次请求后返回，旧结果会覆盖最新一次导航结果，滚动/高亮落在错误书签。

## What Changes

- `useBookmarkLogic` 增加 `navSeqRef` 导航请求序号：每次处理 F2 递增，await 返回后若序号不是最新（或 cancelled）则丢弃结果。
- 新增回归测试：两个 pending 请求乱序返回，仅应用第二次（最新）结果。
- 同步 OpenSpec `async-navigation-isolation`。

## Capabilities

### Modified Capabilities

- `async-navigation-isolation`：补充连续书签导航请求乱序丢弃契约。

## Impact

- 前端：`frontend/src/hooks/useBookmarkLogic.ts`、`useBookmarkLogic.test.ts`。
