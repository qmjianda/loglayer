# Design

## Context

编码能力（`file-encoding-support`）已合并，后端有 399+ 单测/集成测试，但 `tests/e2e/` 只覆盖 UTF-8 文件；状态栏编码选择器、切换后视图重建、监视追加编码等跨栈链路没有浏览器级验收。性能方面，`benchmark_guard.py` 只测 UTF-8 字节索引，新增的 `scan_line_offsets`（按编码行分隔符正则扫描）没有预算约束。

发布侧：版本号散落在 `package.json`、`package-lock.json`、`backend/loglayer/__init__.py`、`README.md` badge、`AGENTS.md`，目前靠手工同步；用户已明确要求按里程碑发版，而不是每次合并都发布。

## Goals / Non-Goals

**Goals:**

- 用一条 e2e 覆盖“GBK 打开 → 状态栏自动检测 → 手动切 UTF-8 → 切回自动 → 监视追加”主链路。
- 为编码行扫描增加确定性 CI 预算，防止数量级回退；提供手动大文件基准脚本用于发版前对比。
- 一条命令同步/校验全部版本号来源，并在 AGENTS 固化里程碑发版规则。

**Non-Goals:**

- 不改变编码检测、解码、缓存等产品行为。
- 不新增 e2e job 或修改 CI 结构；编码 e2e 纳入既有 light 套件。
- 不自动生成 CHANGELOG（仍由 git-cliff 负责），不自动打 tag 或发布。

## Decisions

### 1. 编码 e2e 放在 light 套件

新增 `tests/e2e/test_encoding_ui.py`，用一个 4 行 GBK fixture：

1. 打开文件，断言中文行可见、编码选择器 value=`auto` 且自动项文本含 `GBK`。
2. `select_option("utf-8")`，等待 value=`utf-8`，断言中文文本消失（GBK 字节按 UTF-8 解码为替换字符）。
3. `select_option("auto")`，等待 value=`auto`，断言中文恢复。
4. 打开监视并追加一行 GBK 字节，断言“新增 1 行”和追加中文可见。

选择 GBK 而不是 UTF-16：GBK 与 UTF-8 都是单字节换行，切换只影响解码，能稳定验证“编码变化触发重建”，不引入 UTF-16 行边界差异。状态栏选择器已有 `aria-label="文件编码"`，用 `page.get_by_label` 定位，避免依赖样式。

### 2. benchmark_guard 增加编码字段

`BenchmarkResult` 增加 `encoded_index_duration_seconds`，默认预算 0.5s（50k 行 GBK fixture 实测约 0.01s，预留两个数量级）。测量直接调用生产函数 `loglayer.encoding.scan_line_offsets`，fixture 由中文行编码为 GBK，行数与 UTF-8 fixture 一致。JSON 输出新增字段，`parse_result` 校验为正数，单元测试同步更新；旧字段语义不变。

另新增 `tests/benchmarks/benchmark_encoding.py`（不接入 CI）：生成指定行数的大日志，分别以 UTF-8/GBK/UTF-16 LE 扫描，输出 `{encoding, lines, seconds, bytes}` JSON，供发版前对比。

### 3. release 脚本用定向替换，不重排 lockfile

`tools/release.py` 提供纯函数：

- `collect_versions(root)` 读取五个来源；
- `check_versions(root)` 返回不一致项列表；
- `sync_version(version, root, dry_run=False)` 定向替换并返回变更文件列表。

`package-lock.json` 只替换顶部根 `version` 与 `packages[""]` 的 `name+version` 块，不 `json.dump` 整个文件，避免 npm 格式差异造成大 diff。README 同时替换 badge URL 与 alt 文本；AGENTS 替换“当前 x.y.z”。脚本不处理 CHANGELOG/tag，`--check` 退出码 1，非法版本号退出码 2。

### 4. 版本一致性进入既有测试

`tests/unit/test_engineering_foundation.py` 增加断言：README badge、AGENTS 当前版本与 `package.json` 一致。这样无需新增 CI 步骤即可防止漏改；`tools/release.py --check` 仍可在本地/发布前单独运行。

## Risks

- e2e 切换编码会触发重新索引，等待时间需用 `expect` 轮询而非固定 sleep；fixture 保持 4 行以控制耗时。
- benchmark 预算受 CI 机器影响；0.5s 对 ~2MB fixture 足够宽松，仍能拦住 10 倍以上回退。
- 版本替换依赖固定文案（README badge、AGENTS“当前”）；若未来改文案，`--check` 会失败并提示来源，不会静默漏改。
