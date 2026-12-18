# Design

## Context

`TreeNode` 当前 effect 条件 `isExpanded && isExpandable && children === null && !isLoading`。右键刷新将 children 置空、loading 置 false，立即触发新请求；但第一次请求的 Promise 无身份校验，两个请求竞争时最后返回者决定列表内容（可能为旧数据）。这属于异步导航隔离同类问题。

## Decisions

- 在 `TreeNode` 内用 `requestSeqRef = useRef(0)` 做单调请求序号；发起请求时 `const seq = ++requestSeqRef.current`，`.then/.catch` 先校验 `requestSeqRef.current === seq` 再更新 `children/isLoading`。
- 路径/isRoot 重置 effect 与卸载 cleanup 均 `requestSeqRef.current += 1`，使旧请求失效；不依赖 AbortController（`listDirectory` 接口无 signal 参数）。
- 组件保持原有 UI/交互与树语义，不改 `listDirectory` 契约。

## Risks

- 低：仅异步响应落地条件；目标测试 + 全量 vitest/build 与 e2e 验证。
