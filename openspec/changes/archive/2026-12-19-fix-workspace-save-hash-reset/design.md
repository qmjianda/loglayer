# Design

## Context

`lastSavedHashRef` 仅存最近成功保存/恢复会话的 JSON 哈希；`getSessionHash` 不包含工作区根路径，只含文件相对/绝对路径、打开状态、图层与 activeFilePath。因此跨工作区切换后同一文件的会话哈希可能相同，旧基线会错误抑制保存。

## Decisions

- 在 `useEffect([workspaceRoot?.path])` 开头重置 `lastSavedHashRef.current = ''`；包含工作区切换与切换到空工作区（null）两种分支。
- 不改变 `getSessionHash` 格式或 saveConfig 逻辑；恢复成功后 `loadConfig` 仍按恢复内容设置新哈希，避免恢复后立即重复保存。

## Risks

- 低：仅重置比较基线，最多在切换后首次 auto-save 时执行一次保存；测试、全量 vitest/build 与相关 e2e 验证。
