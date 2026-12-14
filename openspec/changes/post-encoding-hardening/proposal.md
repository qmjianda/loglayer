# Proposal

## Why

P2 编码支持已合并到 main，但验证仍集中在后端单测/集成测试：浏览器 e2e 没有 GBK 文件的打开、状态栏编码切换与追加链路，编码行扫描也没有性能回归护栏。同时发布流程仍靠手工同步多处版本号，且缺少“合并不发版、里程碑才发版”的明确规则，容易再次出现每次合并都发版的问题。

## What Changes

- 新增编码 UI e2e：打开 GBK 日志后中文正常显示、状态栏显示自动检测结果；切换到 UTF-8 后内容按新编码重建，切回自动检测后恢复；监视追加的 GBK 行按会话编码正确解码。
- 扩展确定性性能护栏：在 `benchmark_guard.py` 中加入 GBK 行偏移扫描耗时预算，防止编码扫描路径出现数量级回退。
- 新增手动大文件编码基准脚本：对同一份大日志分别以 UTF-8/GBK/UTF-16 扫描并输出耗时/行数 JSON，供发版前人工对比。
- 新增 `tools/release.py`：`--check` 校验版本号在 `package.json`、`package-lock.json`、后端 `__version__`、README badge、AGENTS 中一致；`--version` 一次性同步，支持 `--dry-run`。
- 在 `AGENTS.md` 固化里程碑发版规则与发布检查命令。
- 为发布脚本补充单元测试，并把版本一致性检查接入既有测试。

## Capabilities

### New Capabilities

<!-- 本次为测试、工具链与文档加固，不改变产品行为，skip_specs=true。 -->

### Modified Capabilities

<!-- 无 spec 层面行为变化。 -->

## Impact

- 测试：`tests/e2e/test_encoding_ui.py`、`tests/benchmarks/benchmark_guard.py`、`tests/benchmarks/benchmark_encoding.py`、`tests/unit/test_benchmark_guard.py`、`tests/unit/test_release_tool.py`、`tests/unit/test_engineering_foundation.py`。
- 工具：新增 `tools/release.py`。
- 文档：`AGENTS.md` 发布节奏与发布检查。
- CI：沿用既有 `benchmark_guard.py` 步骤，无需新增 job。
