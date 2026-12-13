# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `utils/scrollMemory.test.ts`：读写、LRU 淘汰、重复 key 刷新。
- [x] 1.2 新增 `utils/viewerGeometry.test.ts`：0 行、普通文件、30M 缩放、窗口边界。
- [x] 1.3 新增 `components/logViewer/LogViewerOverlays.test.tsx`：菜单项/复制整行/JSON 展开。
- [x] 1.4 运行测试确认失败（红，模块不存在）。

## 2. 实现

- [x] 2.1 新增 `utils/scrollMemory.ts`，替换 LogViewer 模块级 Map。
- [x] 2.2 新增 `utils/viewerGeometry.ts` + `hooks/useViewerGeometry.ts`；LogViewer 改用 hook，删除未用 `viewportWidth`。
- [x] 2.3 新增 `LogViewerOverlays`，替换三个 portal JSX。
- [x] 2.4 运行新增测试转绿（15 passed）；现有 LogViewer 测试保绿（14 passed）。

## 3. 验证

- [x] 3.1 新增 15 例通过
- [x] 3.2 `npx tsc --noEmit`
- [x] 3.3 `npm run lint` / `npm run format:check`
- [x] 3.4 `npm test` 全绿（76 files / 396 tests，130.99s）
- [x] 3.5 `npm run e2e` 58 passed（重点 split/scroll，225.25s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate log-viewer-decomposition --strict`
- [x] 4.2 归档变更
