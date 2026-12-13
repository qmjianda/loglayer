# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_level_stats_service.py`：改名后的 `NativeFilterLayer` 子类可统计并作为父过滤条件。
- [x] 1.2 同文件：改名后的 `LevelLayer` 子类按等级正则统计。
- [x] 1.3 同文件：无 `stats_query()` 的旧式图层仍可统计。
- [x] 1.4 同文件：`invalidate` 后 `append` 返回 False 且缓存不复活。
- [x] 1.5 运行测试确认失败（红，服务/能力方法不存在）。

## 2. 实现

- [x] 2.1 新增 `bridge/level_stats.py`：常量、`scan_log_level_stats`、`LevelStatsService`。
- [x] 2.2 `FileBridge` 初始化服务；统计方法改薄委托；诊断走 `snapshot()`；删除旧状态字段。
- [x] 2.3 `Component.stats_query()` 与 `LevelLayer` 覆盖。
- [x] 2.4 `StatsWorker` 按能力收集任务（拆 `_collect_tasks` / `_execute_tasks`），删除类名字符串判断。
- [x] 2.5 运行新增测试转绿；现有 14 例统计测试不改仍绿。

## 3. 验证

- [x] 3.1 相关测试 36 passed
- [x] 3.2 `python3 -m pytest -q` 全绿（317 passed / 31.21s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 `grep -n "__class__.__name__"` 无 Filter/Level 判断
- [x] 3.5 `npm run e2e` 58 passed（227.51s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate level-stats-service --strict`
- [x] 4.2 归档变更
