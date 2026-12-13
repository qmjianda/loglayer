# Tasks

## 1. 基线与红测试

- [x] 1.1 新增时间过滤参考实现与合成 fixture 辅助（有序、乱序、缺失时间戳、边界值、多图层组合），运行参考实现自测，确认同一输入重复计算结果稳定可复现
- [x] 1.2 新增 `tests/benchmarks/benchmark_time_filter.py`：小 fixture 默认运行，`--large` 读取 1.3GB `tests/logs/large_test.log`；先记录变更前端到端基线（首次约 135s、重复范围），输出 JSON 并可复现
- [x] 1.3 编写行为验收测试并确认先红：自动检测格式图层配置生效、时间索引复用（第二次不同 start/end 不重建）、时间独占快速路径不再逐行回调时间层；运行 `python3 -m pytest tests/unit/test_time_filter_performance.py -q` 确认失败原因是接口缺失/配置被覆盖，而不是测试自身错误

## 2. 快速时间解析

- [x] 2.1 新增 `backend/loglayer/time_parse.py`：按 `(pattern, format)` 分派 ISO/标准日期时间（含毫秒、`Z`、偏移）、log4j 逗号毫秒、US 日期、`HH:MM:SS`、Unix 秒/毫秒；自定义格式走 `strptime` + 有界 LRU；运行格式矩阵 parity 单测，逐项与旧 `strptime` 结果一致
- [x] 2.2 将 `TimeLayer` 接入快速解析器，保持 pattern/format/start/end 字段与过滤语义不变；运行有序/乱序/缺失/边界用例，结果与 1.1 参考实现一致
- [x] 2.3 修复自动检测格式时间范围图层的配置绑定（初始化顺序导致 start_time/end_time 被覆盖），接入快速解析；运行配置生效、范围内外、`exclude_outside_range` 与未配置范围用例全绿
- [x] 2.4 将相对时间图层改为预编译正则 + 共用解析器，运行相对时间边界与缺失时间戳用例，结果与变更前一致

## 3. 时间索引

- [x] 3.1 新增 `backend/loglayer/time_index.py`：按块记录精确 min/max、missing 计数与全局 sorted 标志；运行空文件、全缺失、单块、多块、块边界、乱序用例
- [x] 3.2 实现索引查询：块 min/max 剪枝 + 候选行精确比较，sorted 时支持块二分；运行每个查询结果与 1.1 参考实现逐行一致（含 `exclude_outside_range=False` 的缺失行保留语义）
- [x] 3.3 在 `LogSession` 增加会话级索引缓存（key = pattern/format），文件内容变化时清空；运行二次不同范围不重建、格式变化重建、文件追加后不返回陈旧结果的单测

## 4. 预过滤与管线接入

- [x] 4.1 新增 `LineReader`（基于 session 行偏移/`read_bytes`）与 `PrefilterResult`，实现整行读取、UTF-8 `errors="ignore"` 解码、取消检查与进度回调；运行读取边界（空行、末行、超长行）单测
- [x] 4.2 在 `PipelineWorker` 接入图层可选预过滤：时间独占时跳过 rg match-all 与逐行回调；时间 + 文本/等级、时间 + 自定义 logic（图层前后顺序）、时间 + 搜索均按原顺序求交；运行组合测试，结果与参考实现一致，且用计数器验证时间层 `filter_line` 未被逐行调用
- [x] 4.3 增量 watch 路径（`bounded_input` / `line_base`）禁用索引与预过滤，回退快速逐行解析；扩展 `tests/integration/test_file_watch_refresh.py`，验证追加范围内/外行、旧可见集不被破坏、无陈旧索引

## 5. 基准、文档与降级开关

- [x] 5.1 增加 CI 守卫：小 fixture 上断言索引只构建一次、窄范围查询读取行数显著少于总行数、结果与参考实现一致；运行 `python3 -m pytest tests/unit/test_time_filter_performance.py tests/benchmarks -q`，确认在 CI 时间预算内通过
- [x] 5.2 更新 `docs/BENCHMARKS.md` 记录 1.3GB 时间过滤前后数据与复现命令；在 `docs/LAYER_DEV_GUIDE.md` 补充内部可选预过滤协议（内置层使用，插件默认返回 `None` 不受影响），验证文档命令可按原样执行
- [x] 5.3 实现 `LOGLAYER_DISABLE_TIME_INDEX=1` 诊断降级：跳过索引与预过滤，仅走快速逐行解析；运行同一 fixture 验证结果正确且耗时仍优于旧基线

## 6. 集成验证

- [x] 6.1 运行 `python3 -m pytest tests/unit/ tests/integration/ -q` 与 `ruff check backend tests`，确认全绿且无遗留调试输出
- [x] 6.2 运行 1.3GB 手动基准：首次时间过滤 ≤ 基线/4（117.3s → 28.4s）、1% 窄范围重复查询 <1s（0.53s）、10% 范围复用索引（5.3s）；记录机器、命令与结果到 `docs/BENCHMARKS.md`
- [x] 6.3 回归既有索引/搜索/等级过滤基准（`python3 -m pytest tests/benchmarks/test_benchmark_guard.py -q` 或仓库既有守卫），确认无数量级回退

## Workflow follow-up

- 按项目要求运行 `/opsx-verify` 与 `openspec-cn validate --change time-filter-performance`，确认规格、实现与测试一致。
- 验证通过后归档该变更。
