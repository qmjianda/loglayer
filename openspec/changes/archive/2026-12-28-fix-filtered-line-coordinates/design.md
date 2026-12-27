# Design

- **根因**：过滤视图下前端同时使用物理行号（ gutter/书签/搜索结果/后端接口）与可视行索引（`highlightedIndex`/`scrollToIndex`/`ReadVisibleLines.start_line`），但缺少统一换算约定与逆向映射接口；跳转行入口直接把物理行号当可视索引，并把可见行数当物理总行数，状态栏当前行直接显示可视索引。
- **后端防线**：在协议与会话层补齐 `visual_to_physical` 逆变换（`line-viewer` 坐标唯一权威），过滤位图 `select(visual)` 得到物理行；无过滤时 identity；越界/缺失返回 `-1`；只读命令无需取消/栅栏。
- **前端共享防线**：
  - `utils/lineCoordinates.ts` 固化「物理 1-based 行号 → 可视 0-based 索引」转换与「跳转总行数取物理 `rawCount`」规则，避免每个入口各自减一。
  - `hooks/useHighlightedPhysicalLine.ts` 统一把 `highlightedIndex`（可视）解析为物理行号，依赖文件、高亮、视图版本（`lineCount` + 管线更新计数）刷新，并在卸载/切换时丢弃迟到结果。
- **受惠入口**：状态栏当前行、`Ctrl+G` 跳转框预填/上限/跳转；书签/搜索结果/工作区搜索已有物理→可视换算保持不变。
- **兼容**：无过滤时 `rawCount == lineCount` 且双向映射为 identity，行为不变；`PhysicalToVisualIndex` 语义不变。
- **验证**：先红宿主 1 条 + 前端 5 条测试（发起新 RPC 缺失编译红 / 工具缺失红）；修复后目标测试、`cargo test --workspace`、`cargo check`、`perf_gate`、前端 tsc/lint/format/protocol/build/vitest 全绿。
