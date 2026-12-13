# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/bridge_client.test.ts`：500 抛 `BridgeHttpError(status/endpoint)`。
- [x] 1.2 同文件：200 非 JSON 抛错；200 JSON 正常返回。
- [x] 1.3 运行测试确认失败（红，`requestJson` 不存在）。

## 2. 实现

- [x] 2.1 新增 `BridgeHttpError` 与 `requestJson`；`post/get/put` 接入。
- [x] 2.2 `useSearch` 改为静态导入，删除动态 `import()`。
- [x] 2.3 运行测试转绿（3 passed）。

## 3. 验证

- [x] 3.1 `npx tsc --noEmit`
- [x] 3.2 `npm run lint` / `npm run format:check`
- [x] 3.3 `npm test` 全绿（70 files / 373 tests，124.86s）
- [x] 3.4 `npm run build` 不再出现 bridge_client 混合导入警告
- [x] 3.5 `npm run e2e` 58 passed（221.65s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate bridge-client-transport --strict`
- [x] 4.2 归档变更
