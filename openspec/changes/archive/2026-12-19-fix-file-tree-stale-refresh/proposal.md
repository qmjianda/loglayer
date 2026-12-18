# Proposal

## Why

`FileTree` 的 `TreeNode` 加载目录内容时直接 `listDirectory(item.path).then(setChildren)`，没有任何请求序号或取消保护。用户在首次加载/展开目录请求尚未返回时点击右键“刷新”，会发起第二次请求；若较早请求晚返回，其旧目录内容会覆盖较新的刷新结果（测试复现：新目录 `new.log` 显示后被迟到 `stale.log` 覆盖，`new.log` 消失）。路径切换/卸载时旧请求也存在迟到污染窗口。

## What Changes

- `TreeNode` 维护递增 `requestSeqRef`：每次目录请求记录序号，响应/异常仅在序号仍为最新时落地；路径变化重置与卸载 cleanup 递增序号使在途请求失效。
- 刷新目录通过既有 `setChildren(null) + setIsLoading(false)` 触发新请求，新请求立即推进序号，旧请求响应/错误被忽略。
- 新增 `FileTree.test.tsx` 回归用例模拟“首次请求挂起 → 刷新成功 → 较早响应迟到”时序。

## Capabilities

### Modified Capabilities

- `file-tree-navigation`：目录请求并发/刷新竞态隔离与迟到响应丢弃。

## Impact

- 前端：`frontend/src/components/FileTree.tsx`、`frontend/src/components/FileTree.test.tsx`；不改变正常加载/刷新/折叠交互。
