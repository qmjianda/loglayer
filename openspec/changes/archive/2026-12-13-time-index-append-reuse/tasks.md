# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_time_index_extend.py`：计数 reader 只读新增行。
- [x] 1.2 同文件：部分块（1500+600）扩展 query 与全量 build 一致。
- [x] 1.3 同文件：乱序追加 sorted=false。
- [x] 1.4 同文件：取消时原索引不变且可重试。
- [x] 1.5 运行测试确认失败（红，`extend` 不存在）。

## 2. 实现

- [x] 2.1 `TimeRangeIndex` 保存 `last_key`，抽 `_read_key`，实现事务式 `extend`。
- [x] 2.2 `TimeLayer.build_prefilter` 缓存落后时先 extend，失败回退 build。
- [x] 2.3 `FileBridge` append 保留缓存；非纯追加清空；watch 全量分析启用 line_reader 预过滤。
- [x] 2.4 更新集成测试断言（缓存保留 + 扩展后 total_lines=4）。
- [x] 2.5 新增测试转绿，现有时间过滤/性能测试保绿（36 passed）。

## 3. 验证

- [x] 3.1 相关测试 36 passed
- [x] 3.2 `python3 -m pytest -q` 全绿（321 passed / 32.30s）
- [x] 3.3 `ruff check backend tests`
- [x] 3.4 `npm run e2e` 58 passed（227.03s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate time-index-append-reuse --strict`
- [x] 4.2 归档变更
