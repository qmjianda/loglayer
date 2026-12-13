# Design

## Decisions

1. **索引文档以代码与 BENCHMARKS 为唯一事实源**
   - 当前实现：`IndexingWorker.run` 单线程 `re.finditer(b"\n", mmap)`，偏移写入 `array('Q')`，每 100 万行发进度。
   - 基线引用 `docs/BENCHMARKS.md`：1.3GB / 22,919,353 行，`fast_indexing` 2.746s、threaded 4.265s；不另造数字。
   - 已否决方案写明原因：multiprocessing（IPC/合并/内存，收益不足）、numpy（新增依赖 + 全量拷贝）、lazy（随机访问/搜索/goto 复杂度）。

2. **e2e 生命周期只保留一种表述**
   - 默认强制杀掉 12345/3000 再启动；`--reuse` 或 `LOGLAYER_E2E_REUSE=1` 才复用；不会自动复用。

3. **注释同步**
   - `LogRow` 的虚拟化来源改为 LogViewer 固定窗口；react-virtuoso 仅用于搜索结果面板。

## Test Strategy

- 文档无运行时测试；用 `grep` 校验不存在 23s/未落地方案表述、AGENTS 两处生命周期一致。
- `openspec-cn validate docs-drift-correction --strict`。
- 不运行 e2e（无代码行为变化）；F6 e2e 已覆盖 LogRow 渲染路径。
