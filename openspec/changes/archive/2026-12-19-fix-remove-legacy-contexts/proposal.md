# Proposal

## Why

`frontend/src` 保留一组旧状态管理与查询解析死代码，均无任何生产/测试引用：

- `contexts/FileContext.tsx`、`contexts/LayerContext.tsx`、`contexts/index.ts`：早期 React Context 全局状态方案，现由各 domain hooks + zustand stores 接管；
- `utils/sqlParser.ts`：旧版 SQL-like 查询转换工具，当前搜索链路未接线。

它们持续占用源码/类型检查并可能被误用（如 SQL parser 自身语义与当前字面量搜索不一致）。先红契约测试显示这 4 个文件仍存在。

## What Changes

- 删除 `frontend/src/contexts/` 下 3 个旧 Context 文件与 `frontend/src/utils/sqlParser.ts`。
- 扩展 `legacyComponentGuard.test.ts` 覆盖上述路径与导入模块名，禁止回流。
- 不影响现有 hooks/zustand/per-tab 搜索与类型检查。

## Capabilities

### Modified Capabilities

- `code-quality-gates`：废弃状态管理与查询解析工具清理及防回流契约。

## Impact

- 前端：删除 4 个死文件，更新 1 个契约测试；无运行时行为改动。
