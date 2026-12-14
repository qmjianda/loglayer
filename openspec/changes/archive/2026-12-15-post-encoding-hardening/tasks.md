# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_release_tool.py`：版本读取/同步/校验、非法版本拒绝、dry-run 不写文件、lockfile 只改根版本。
- [x] 1.2 扩展 `tests/unit/test_benchmark_guard.py`：新字段解析、编码扫描预算失败信息、默认预算为正。
- [x] 1.3 新增 `tests/e2e/test_encoding_ui.py`：GBK 打开/状态栏自动检测/切 UTF-8/切回自动/监视追加。
- [x] 1.4 运行新增测试确认失败（1.1/1.2 因实现缺失而红；1.3 对现有功能应绿，用于锁定行为）。

## 2. 发布工具

- [x] 2.1 新增 `tools/release.py`：`collect_versions`/`check_versions`/`sync_version`，CLI `--check`、`--version`、`--dry-run`。
- [x] 2.2 覆盖 `package.json`、`package-lock.json` 根版本、后端 `__version__`、README badge/alt、AGENTS 当前版本。
- [x] 2.3 在 `tests/unit/test_engineering_foundation.py` 增加版本来源一致性断言。

## 3. 性能护栏

- [x] 3.1 扩展 `tests/benchmarks/benchmark_guard.py`：GBK fixture + `scan_line_offsets` 耗时字段与预算。
- [x] 3.2 新增 `tests/benchmarks/benchmark_encoding.py`：手动大文件 UTF-8/GBK/UTF-16 对比脚本。

## 4. 文档

- [x] 4.1 `AGENTS.md` 增加里程碑发版规则、`tools/release.py` 用法与发布前检查清单。

## 5. 验证

- [x] 5.1 `python3 -m pytest tests/unit/test_release_tool.py tests/unit/test_benchmark_guard.py tests/unit/test_engineering_foundation.py -q` 全绿。
- [x] 5.2 `python3 -m pytest -q` 全绿。
- [x] 5.3 `python tests/benchmarks/benchmark_guard.py` 通过并输出新字段。
- [x] 5.4 `python3 -m pytest tests/e2e/test_encoding_ui.py -m e2e -q` 通过（需前后端环境）。
- [x] 5.5 `ruff check backend tests tools` 通过。
- [x] 5.6 `openspec-cn validate post-encoding-hardening --strict` 通过。
