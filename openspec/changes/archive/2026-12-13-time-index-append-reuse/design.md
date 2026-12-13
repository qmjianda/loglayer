# Design

## Context

`TimeRangeIndex.build` 按 1024 行一块记录 min/max/parsed/missing；`total_lines` 固定。追加后旧块仍有效，仅最后一个未满块与新增行需要更新。`TimeLayer` 以 `(pattern, format)` 为缓存 key，缓存上限 4。

## Decisions

1. **扩展算法**
   - `extend` 从 `self.total_lines` 扫描到 reader 的 `line_count`。
   - 若旧总行数不是块大小整数倍，复制最后一个部分块并在其上继续聚合；否则追加新块。
   - 为支持有序性判断，`build` 保存最后一个可解析时间键 `last_key`，`extend` 从它继续比较。
   - 使用本地 `blocks` 列表与块副本，全部成功后才替换 `self.blocks/total_lines/sorted/last_key`；取消或异常返回 False，原索引不变。
   - 解析逻辑抽 `_read_key`，build/extend 共用前缀读取与整行回退。

2. **调用方**
   - `TimeLayer.build_prefilter`：`index.total_lines < reader.line_count` 时先 extend；extend 失败或索引比 reader 长则全量 build。
   - `FileBridge`：仅 append 且 `not delta.touched_last_line` 保留缓存；其他变化清空。`touched_last_line` 表示追加补完了旧最后一行，旧块内容不再可信。

3. **不变量**
   - 扩展后 `total_lines == reader.line_count`；块数 = `ceil(total_lines/block_size)`。
   - 扩展结果与全量 build 对同一 reader 的 query 输出逐行一致（含 include_missing 与多区间）。
   - 扩展只读取 `index >= old_total_lines` 的行。

## Test Strategy

- 新增 `tests/unit/test_time_index_extend.py`：
  - 计数 reader 断言只读新增行；
  - 部分块边界（1500 + 600）扩展后 query 与全量 build 一致；
  - 乱序追加更新 sorted；
  - 取消时索引不变且可重试。
- 集成测试更新：append 后缓存保留；下一次全量分析后 `total_lines` 等于新行数。
- `pytest` 全量 + `npm run e2e` 58 例（watch tail 路径）。

## Risks / Trade-offs

- 块列表浅拷贝 O(块数)（22.9M 行约 22k 块），远小于全量扫描成本。
- 缓存保留依赖“append 是纯尾部追加”判定；`touched_last_line` 与 rewrite/replace 已显式清空兜底。
