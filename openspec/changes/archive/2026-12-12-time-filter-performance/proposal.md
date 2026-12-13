# Proposal

## Why

在 1.3GB / 2291 万行日志上启用时间范围过滤时，过滤管线逐行执行 Python `re.search` + `datetime.strptime`。微基准实测约 5.9µs/行，线性外推约 135s（相对时间约 189s）；而同样文件上的搜索、等级过滤走 ripgrep 只需约 1s。时间过滤是当前唯一数量级落后的内置能力，用户会等待分钟级。

### 根本问题

- 时间过滤的本质是“找出时间戳落在区间内的行”，而不是“每一行都必须用通用 `strptime` 解析一次”。
- 默认时间格式是可快速解析的 ISO 类格式，`strptime` 是通用慢路径，却被当成唯一路径。
- 日志通常按时间有序；即使无序，也可以先建立轻量的块级时间范围索引，避免每次修改 start/end 都全量重解析。
- 现有管线把 logic 层当作“每行回调”，无法利用“区间过滤只需扫描候选块/二分”这一结构。

### 为什么是现在

- 大文件是核心场景，仓库已有 1.3GB fixture 与可复现基准；该热点已被实测确认，收益可量化。
- 不引入 Wasm/原生扩展即可获得 10x+ 改善，风险低。Wasm 评估的结论是先把时间过滤优化放在 P0。

## What Changes

- 新增快速时间戳解析：对内置支持的格式（ISO 8601、标准日期时间、log4j、US、`HH:MM:SS`、Unix 时间戳）使用 `datetime.fromisoformat`、手工字段解析或数值比较，避免逐行 `strptime`；自定义格式保留 `strptime` 回退并加有限缓存。
- 新增会话级“时间范围索引”：首次时间过滤扫描时构建按块的精确 min/max 时间戳与全局有序标记；后续不同 start/end 的查询只扫描候选块（有序日志可二分），不再全量逐行解析。
- 时间过滤图层支持“预过滤”接口：过滤管线先得到时间层精确可见集，时间层不再参与逐行回调；与文本/等级/其他 logic 层组合时，剩余图层只对候选行执行并求交。
- 修复 `TimeRangeFilterLayer` 配置绑定 bug（`super().__init__` 之后把 `start_time/end_time` 覆盖为 `None`，导致配置的时间范围被吞掉）。
- 保持 `TimeLayer`、`TimeRangeFilterLayer`、`RelativeTimeFilterLayer` 的现有配置字段与过滤语义不变；增量 watch 场景回退到快速逐行解析路径（不启用索引），确保正确性。
- 新增验收与基准测试：解析 parity、排序/乱序/缺失时间戳、与多图层组合、1.3GB 基准。

## Capabilities

### New Capabilities

- `time-range-filtering`: 时间范围过滤的正确性与性能契约，覆盖快速时间解析、块级时间索引、有序/乱序日志、与其他图层组合，以及增量 watch 的正确性回退。

### Modified Capabilities

<!-- 本变更不改变既有 spec 的需求：持久化缓存与管线缓存语义沿用
     index-metadata-cache、search-and-pipeline-cache；新增的时间索引为会话级内存结构，
     不改变 SQLite 缓存契约。 -->

（无）

## Impact

- **后端代码**：`backend/loglayer/builtin/time.py`、`time_range.py`；新增时间解析/时间索引模块；`backend/loglayer/bridge/workers.py`、`file_bridge.py`、`session.py`；`core.py` 的图层预过滤协议。
- **测试**：新增 `tests/unit/test_time_filter_performance.py`；扩展 `tests/unit/test_pipeline.py`；`tests/benchmarks/` 增加小 fixture 守卫与 1.3GB 手动基准。
- **API**：REST/WS 载荷与 `visible_indices` 格式不变；前端无需改动。
- **性能目标**：1.3GB 稠密时间戳日志首次时间过滤相对现状 ≥4x 改善（参考环境 117.3s → ≤30s）；同一会话内命中 ≤1% 行数的范围修改 <1s；更大范围复用索引、耗时随候选行数增长。10x 目标留给 P1 native/Wasm 阶段。
- **依赖**：不新增第三方依赖，仅使用 Python 标准库。
- **非目标**：不引入 Wasm/Rust；不做通用 logic 层“一次扫描 + bitset”重构；不新增 SQLite 表；不修改前端时间图层表单；不优化非时间类 logic 层。
