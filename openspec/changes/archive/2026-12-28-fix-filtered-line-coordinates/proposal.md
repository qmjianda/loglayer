# Proposal

## Why

日志查看器在过滤视图下存在两套行坐标：**物理行号**（源文件行号，主行号列与所有后端接口的寻址依据）与**可视行索引**（过滤后可见行序号）。规范要求行号显示、跳转、书签与搜索导航统一以物理行号对外、内部换算为可视索引，但多个前端入口直接把两者混用：

- `Ctrl+G` 跳转到行把用户输入的物理行号直接当作可视行索引（`lineNum - 1`）传给 `handleJumpToLine`，并使用过滤后的可见行数（`lineCount`）作为合法范围上限；过滤后输入物理行号（如 1..1000 可见 5 行时输入 500）被误判越界，输入范围内的行号则跳到错误的可见行。
- 状态栏“当前行”与跳转框预填值使用 `highlightedIndex + 1`（可视序号），与主行号列显示的物理行号不一致；过滤视图下高亮第 1 条可见行（物理行 421）时状态栏显示“行 1”，再打开跳转框预填 1 也会跳错。
- 后端仅提供 `physicalToVisualIndex`，缺少 `visualToPhysicalIndex` 逆变换，前端无法把当前高亮的可视行解析回物理行号。

## What Changes

- 协议新增只读命令 `VisualToPhysicalIndex { fileId, visualIndex }` / 结果 `PhysicalIndex { physicalIndex }`，与现有 `PhysicalToVisualIndex` 对称；会话实现 `Session::visual_to_physical`：过滤视图返回可见位图对应物理行，无过滤返回原索引，越界/未打开返回 `-1`；重新生成 `frontend/src/generated/rpc`。
- 前端新增共享坐标换算工具与 Hook：`utils/lineCoordinates.ts`（`gotoLineTotalLines`、`resolveGotoLineVisualIndex`）与 `hooks/useHighlightedPhysicalLine.ts`（可视高亮索引 → 物理行号，视图版本变化重新解析并丢弃过期结果）。
- `App.tsx`：跳转到行上限改为物理原始行数（`rawCount`，缺省回退 `lineCount`）；提交物理行号先经 `resolveGotoLineVisualIndex` 换算为可视索引再 `handleJumpToLine`（带当前文件栅栏）；状态栏当前行与跳转框预填值改用解析后的物理行号（`+1` 显示）。
- 新增先红后绿回归：宿主 `filtered_view_maps_physical_and_visual_line_indexes_both_ways`（含无过滤、过滤后双向映射、越界与缺失会话）；前端 `lineCoordinates.test.ts` 与 `useHighlightedPhysicalLine.test.tsx`。

## Capabilities

### Modified Capabilities

- `log-viewer-rendering`：新增「过滤视图下行号坐标以物理行号对外并双向换算」Requirement（跳转行、当前行/预填、协议逆映射 3 场景）。

## Impact

- 协议：`crates/loglayer-protocol/src/rpc.rs`；生成类型 `frontend/src/generated/rpc/*`
- 宿主：`crates/loglayer-local/src/{state,host}.rs`
- 前端：`frontend/src/{App.tsx,bridge_client.ts,utils/lineCoordinates.ts,hooks/useHighlightedPhysicalLine.ts}` 及新增测试
- 版本号/依赖不变；无团队功能改动
