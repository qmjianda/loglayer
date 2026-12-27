# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::filtered_view_maps_physical_and_visual_line_indexes_both_ways`：新增 `VisualToPhysicalIndex` 协议命令缺失/旧代码无逆映射先红。
- [x] 1.2 `frontend/src/utils/lineCoordinates.test.ts`：跳转到行未按物理行号换算且上限使用可见行数先红。
- [x] 1.3 `frontend/src/hooks/useHighlightedPhysicalLine.test.tsx`：当前高亮行无法解析为物理行号先红。

## 2. 实现

- [x] 2.1 协议 `RpcCommand::VisualToPhysicalIndex` + `RpcResult::PhysicalIndex`，宿主 `Session::visual_to_physical` 与只读路由接入；重新生成 TS 类型。
- [x] 2.2 前端 `bridge_client.visualToPhysicalIndex`、`utils/lineCoordinates.ts`、`hooks/useHighlightedPhysicalLine.ts`。
- [x] 2.3 `App.tsx` 接入：跳转行总上限用物理原始行数、提交前换算可视索引并带文件栅栏；状态栏/跳转框当前行用解析后的物理行号。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 全绿。
- [x] 3.3 `openspec-cn validate fix-filtered-line-coordinates --strict` 通过并归档主规范；PR CI 与 light E2E 全绿后合并。
