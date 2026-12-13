# Design

## Context

`useBridge` 把 WebSocket 信号回调存进 `callbacksRef`，`App.tsx` 的 `onFileLoaded` 负责把后端索引结果合并进 `files`。当前实现把 `setBridgedCount`、`setTimeout(setActiveFileId)` 放在 `setFiles(prev => ...)` 的更新器里。React 要求更新器是纯函数；StrictMode 会双调用更新器，模块缓存与定时器因此可能重复。

`useFileManagement` 已维护 `filesRef`（每次渲染同步），可作为“当前已提交文件列表”的读取点；`setFiles` 仍保持函数式更新，以正确处理同 tick 的多次事件。

## Decisions

1. **抽出纯函数 `mergeFileLoaded`**
   - 输入 `prev`、`fileId`、`info`，输出下一个文件列表或原数组。
   - 规则：未知非 CLI 文件返回原数组；关闭的非 CLI 文件返回原数组；CLI 未知文件追加；已有打开文件就地更新元数据，保持顺序。
   - 纯函数可独立单测，StrictMode 重放无副作用。

2. **`applyFileLoaded` 负责副作用编排**
   - 先用 `filesRef.current` 判断是否接受（已关闭的非 CLI 文件、未知非 CLI 文件直接返回 false）。
   - 调用 `setFiles(prev => mergeFileLoaded(prev, fileId, info))`，更新器只计算状态。
   - 更新器之外执行 `setBridgedCount`；新文件直接 `setActiveFileId`。
   - 不再用 `setTimeout(..., 0)`：`setFiles` 与 `setActiveFileId` 会在同一批次提交，`activeFile` 由 `files` 派生，无需等下一轮；`useBridge` 的 ref 同步 effect 会处理激活引用。

3. **App 只做接线与后续编排**
   - `onFileLoaded` 调用 `applyFileLoaded`；返回 false 时提前 return，跳过 `triggerUpdate`、`markFileLoaded`、`addRecentFile`、pending jump、级别统计刷新等后续副作用。
   - 返回 true 时保持原有后续逻辑不变。

4. **CLI 文件例外**
   - CLI 文件可能不在列表，仍需加入并激活；若已在列表但已关闭，允许重新激活（避免破坏 CLI 重新加载流程）。

## Test Strategy

- `mergeFileLoaded` 纯函数：
  - 已有打开文件更新元数据且不修改原数组；
  - 关闭文件返回原数组；
  - 未知非 CLI 返回原数组；
  - CLI 未知文件追加。
- `useFileManagement` hook（`renderHook` + `StrictMode`）：
  - CLI 文件加入、激活、写入 bridged count；
  - 关闭文件的迟到信号返回 false，不写 count、不激活；
  - 已有文件更新，列表顺序不变；
  - 连续两次 `applyFileLoaded` 不产生重复条目。
- 回归：现有前端测试、`tsc`/`lint`/`format:check`、e2e 58 例。

## Risks / Trade-offs

- **激活时机**：去掉 `setTimeout` 后，激活与新文件状态同批提交；若 dockview 面板创建依赖“先渲染文件列表再激活”，e2e 的打开/恢复用例会暴露。失败则回退为 `queueMicrotask`/effect，而不是放回更新器。
- **`filesRef` 滞后**：同一 tick 内多个事件可能读到旧快照；`mergeFileLoaded` 的函数式更新仍保证列表正确，副作用可能对新文件重复设置同一激活值，属于幂等操作。
- **关闭竞态**：若关闭更新尚未提交，`filesRef` 仍显示打开；更新器会以 `prev` 中的 `wasOpen` 再判一次，避免把关闭文件写回列表。极端窗口内 count 可能被写一次，但不影响列表正确性；后续可把副作用改为 effect 消费队列。
