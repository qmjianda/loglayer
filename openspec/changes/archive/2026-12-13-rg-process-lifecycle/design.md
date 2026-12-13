# Design

## Context

五处 rg 调用共享相同底层需求，但实现分叉：

| 调用点 | 形态 | 退出码 | 特殊行为 |
|:-------|:-----|:-------|:---------|
| `compute_search_matches` | 单进程 / bounded input | 0/1 | 取消时返回已收集匹配 |
| `_scan_log_level_stats` | 单进程，text | 0/1 | 错误只打印，不抛 |
| `search_workspace` | 单进程，text JSON | 0/1 | 达到上限主动 terminate |
| `PipelineWorker.run` | 链，binary | 0/1/-13/141 | 下游优先 wait |
| `StatsWorker._run_layer_stats` | 链，final text | 忽略错误 | 只打印 |

## Decisions

1. **`RgProcess`：单进程上下文管理器**
   - `__enter__` 负责 spawn；有 `bounded_input` 时走 `bounded_input.start`，否则 `subprocess.Popen`。
   - `stdout` 暴露给调用方流式解析。
   - `finish(allow_sigpipe, timeout, check, cancelled)`：等待、读 stderr、按退出码集合校验；幂等。
   - `__exit__`：未退出则 terminate/kill；`bounded_input.finish()` 只在无异常时向上抛错。

2. **`RgProcessChain`：链式上下文管理器**
   - 按命令顺序 spawn，前一进程 stdout 接到下一进程 stdin，关闭中间 fd。
   - 仅最后一个进程可设置 `text/encoding/errors`；中间进程保持 binary。
   - `finish` 从下游到上游 wait；超时 kill 并记录失败；`allow_sigpipe` 控制 `-13/141`。
   - `check=False` 返回 failures 供 StatsWorker 打印；`check=True` 抛 `RipgrepError`。

3. **退出码集合集中定义**
   - `PIPE_OK = (0, 1)`，`SIGPIPE_OK = (0, 1, -13, 141)`。
   - 搜索/工作区/级别统计用 `PIPE_OK`；管线用 `SIGPIPE_OK`。

4. **迁移保持解析循环不变**
   - 只替换 spawn/wait/cleanup 样板；`for line in stdout`、取消检查、JSON 解析、统计分桶留在调用方。
   - `search_workspace` 达到上限时调用 `finish(cancelled=True, check=False)` 主动终止。
   - `PipelineWorker` 保留 `_processes` 兼容字段（指向 chain.processes），`_cleanup_processes` 作为兜底保留。

## Test Strategy

- `tests/unit/test_rg_process.py`：
  - 用临时 Python 脚本模拟 rg：输出行、stderr、退出码 0/1/2/-13/141；
  - 取消/超时：脚本 sleep，断言 finish 后进程已退出；
  - bounded input：临时文件 + 读 stdin 的脚本，断言输出与 feeder join；
  - chain：两段脚本，断言管道输出、下游优先 wait、整链无存活进程。
- 回归：`test_search_matching` 相关、`test_pipeline`、`test_stats_worker`、`test_log_level_stats`、`test_workspace_search`、e2e 58 例。

## Risks / Trade-offs

- **行为统一**：`-13/141` 只在管线允许；单进程搜索仍视为错误。保持现有语义。
- **StatsWorker 忽略错误**：`check=False` 保留“打印不抛”的行为。
- **链式 fd 管理**：中间 stdout 必须及时关闭，否则下游无法收到 EOF；迁移时按现有顺序关闭。
- **bounded input 异常**：`__exit__` 在已有异常时不覆盖原始异常。
