# LogLayer

<p align="center">
  <strong>Analyze GB-scale log files locally.</strong><br>
  Fast navigation, search, and layered analysis for developers and SREs.
</p>

<p align="center">
  <a href="https://github.com/qmjianda/loglayer/actions/workflows/ci.yml"><img src="https://github.com/qmjianda/loglayer/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://img.shields.io/badge/version-0.5.1-blue"><img src="https://img.shields.io/badge/version-0.5.1-blue" alt="Version 0.5.1"></a>
  <a href="https://github.com/qmjianda/loglayer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/qmjianda/loglayer" alt="License"></a>
  <a href="https://github.com/qmjianda/loglayer/releases"><img src="https://img.shields.io/github/v/release/qmjianda/loglayer?display_name=tag" alt="Latest release"></a>
</p>

<p align="center">
  <a href="#english">English</a> · <a href="#chinese">中文</a>
</p>

![LogLayer main view](docs/screenshots/main-view.png)

LogLayer is a local log viewer and analysis tool for developers, SREs, and operations teams.
A single native Rust binary serves an embedded React UI: it builds a sparse block line index over
memory-mapped files, computes filtered/search results as bitmaps in parallel, and streams visible
rows to the virtualized browser view without modifying the original log files.

Supported targets: Linux x86_64 and Windows x64. macOS/arm64 is not built yet.

<a name="english"></a>
## English

### Features

- **Native engine**: Rust/Axum/Tokio local host, sparse ~1MiB line checkpoints (no per-line offset array), Rayon parallel scans, adaptive sparse/dense result bitmaps with rank/select.
- **Large files & encodings**: mmap read-only access; UTF-8, UTF-16 LE/BE, GBK/GB18030, Big5, Shift_JIS, EUC-JP/KR, Windows-1252/1251 auto-detection and manual switching; `.gz` logs decompressed to managed workspace cache.
- **Search**: literal/regex, case-sensitive, whole-word, highlight/filter modes; per-tab find bar, search results view, workspace-wide search.
- **Layers**: filter, level, range, JSON Lines field predicates (dot paths, literal dotted keys, array indexes, equals/contains/regex/exists/gt/lt), custom/auto/Unix time ranges, relative time, replace/transform and mask; visual highlight/row-background layers remain in the frontend renderer registry.
- **Bookmarks & annotations**: gutter toggles, comments, next/previous navigation, JSON export.
- **File watching**: append updates extend the sparse index and only scan new bytes; truncation, same-size rewrite, replacement/rotation rebuild with version fences that discard stale results.
- **Workspace persistence & cache**: `.loglayer/workspace.json` stores workspace state, file history, layout, and bookmarks (corrupt documents are backed up and fall back safely); query plans use a byte-budget in-memory LRU cache (resizable/clearable in Settings).
- **UI preserved**: workspace sidebar/file tree, dockview split panels, command palette, keyboard shortcuts, right inspector, debug overlay (`Ctrl/Cmd+Shift+D`), light/dark themes, plugin slots.
- **Access control**: Bearer token (`--token`), read-only mode (`--read-only`), allowed roots (`--allowed-root`), automatic token for non-loopback hosts.

### Install from PyPI (Linux x86_64 / Windows x64)

```bash
pip install --upgrade loglayer
loglayer --no-browser --port 12345
```

Each platform wheel bundles the matching native release binary (Linux static musl, Windows `loglayer.exe`) and a zero-dependency launcher; no network access is required after `pip install`. The launcher requires only Python 3.6+ (including CentOS 7 EPEL `python36`) and uses basic standard-library syntax. Setting `LOGLAYER_BIN=/path/to/loglayer` runs a local binary instead of the bundled one for development or offline testing. The previous Python/FastAPI backend remains available only as the legacy `0.5.0` PyPI release.

### Quick start (from source)

Requirements: Node.js 22.12+ and Rust stable.

```bash
npm ci
npm run build
cargo build --release -p loglayer-local --features embed-frontend
./target/release/loglayer --no-browser --port 12345
# open http://127.0.0.1:12345
```

The `embed-frontend` feature compiles all frontend assets into the binary, so the release binary can run from any directory without `dist/`.

Development (two terminals):

```bash
cargo run -p loglayer-local -- --no-browser --port 12345   # terminal 1
npm run dev                                                 # terminal 2: http://127.0.0.1:3000
```

CLI options:

```bash
loglayer path/to/dir-or-file [more paths...]
loglayer --port 12346 --host 127.0.0.1
loglayer --no-browser
loglayer --token my-secret          # or LOGLAYER_TOKEN
loglayer --read-only                # or LOGLAYER_READ_ONLY=1
loglayer --allowed-root /data       # repeatable; or LOGLAYER_ALLOWED_ROOTS
loglayer --version
```

Options accept both `--option value` and `--option=value`; unknown options, missing values, or invalid values (such as a non-numeric `--port`) print a `[CLI]` error with usage and exit with code 2. `--` ends option parsing so remaining arguments are treated as paths.

### Docker

```bash
docker build -t loglayer .
docker run --rm -p 12345:12345 -v "$PWD:/workspace" loglayer
```

See [DEPLOY.md](DEPLOY.md) for security, build, and release details.

### Built-in layers

| Group | Layer | Behavior |
| --- | --- | --- |
| Processing | Filter | text/regex/case/whole-word filter, optional invert |
| Processing | Level | keep ERROR/WARN/INFO/DEBUG/TRACE/FATAL rows |
| Processing | Range | inclusive physical line range |
| Processing | JSON Field | JSON Lines field predicates (dot/array/literal dotted keys) |
| Processing | Time Range | custom regex + time format |
| Processing | Time Range Filter | auto/Unix timestamp range |
| Processing | Relative Time Filter | last N minutes/hours/days anchored at latest or now |
| Transform | Replace / Transform | regex or literal replacement for displayed/exported text; source stays unchanged |
| Rendering | Highlight / Row Tint | 引擎按可见行计算段与主题无关 `style_token`，前端仅映射主题 CSS |
| System | Bookmarks | gutter marks, comments, export |

See [docs/LAYER_DEV_GUIDE.md](docs/LAYER_DEV_GUIDE.md) and [docs/INDEXING_OPTIMIZATION.md](docs/INDEXING_OPTIMIZATION.md).

### Development checks

```bash
npm run verify               # 统一验证入口（cargo test + protocol + tsc/lint/format + vitest + build）
cargo test --workspace       # Rust engine/host/protocol tests + semantic parity harness
npm run build                # tsc + vite build
npm test                     # Vitest
npm run e2e                  # Playwright light E2E (Rust host + Vite; requires pytest/playwright)
npm run e2e -- --heavy       # 1.3GB heavy E2E (requires tests/logs/large_test.log)
node scripts/smoke.mjs target/release/loglayer  # 单二进制冒烟（UI + RPC 打开/时间过滤/搜索/书签/导出）

# 性能门禁（输出 JSON，预算超限非 0 退出）
cargo run --release --quiet -p loglayer-core --example perf_gate
```

Install E2E test tooling with `python3 -m pip install pytest playwright requests && python3 -m playwright install chromium`.
Generate heavy fixtures with `python3 scripts/gen_big_file.py tests/logs/large_test.log` and
`python3 scripts/gen_dense_fixture.py /tmp/loglayer_dense_1300.log 1.3`.

### API overview

前端通过单一类型化 WebSocket RPC 端点 `/rpc` 连接单写者宿主（`loglayer-protocol` 为单一协议源，
`ts-rs` 生成前端类型）；命令/响应/事件/取消/订阅均带 revision/sequence，`WorkspaceSnapshot` 与事件
投影为前端单一状态层；旧 REST/WS 兼容路由已移除。健康检查与版本：`GET /health`（含 `status/version/platform/protocolVersion`）；
诊断通过 RPC `get_diagnostics` 返回阶段耗时与内存结果复用/重算统计。

### Benchmarks

Reference numbers and methodology are in [docs/BENCHMARKS.md](docs/BENCHMARKS.md).
On an 82MB / 1.7M-line warm fixture: sparse index ~16ms, search ~21–30ms, time filter ~37–39ms.

### Tech stack

- **Backend/local host**: Rust, Tokio, Axum, Rayon, memmap2, encoding_rs, chardetng, regex, flate2, chrono
- **Frontend**: React 19, TypeScript, Vite, Tailwind CSS 4, react-virtuoso, dockview, zustand, radix-ui, lucide-react
- **Tests**: cargo test, Vitest, Playwright (pytest)

<a name="chinese"></a>
## 中文

LogLayer 是面向开发者、SRE 与运维的本地日志查看与分析工具。当前由单个 Rust 原生二进制提供本地服务并内嵌 React 前端：对 mmap 文件建立约 1MiB 的稀疏块行目录（不保存全量行偏移），使用 Rayon 并行扫描并以自适应稀疏/稠密位图保存过滤与搜索结果，浏览器只虚拟化渲染可见行，不修改原始日志。

支持 Linux x86_64 与 Windows x64；macOS/arm64 暂未构建。

### 主要能力

- **原生日志引擎**：稀疏块行目录、编码检测/切换（UTF-8/UTF-16/GBK/GB18030/Big5/Shift_JIS/EUC-JP/KR/Windows-125x）、`.gz` 受管解压、文本/正则/大小写/全词搜索、时间/JSON 字段/级别/区间/替换图层、书签、工作区持久化与内存 LRU 结果缓存。
- **文件监视**：尾部追加只扩展目录并扫描新增字节（含增量计划合并）；同大小改写、截断、轮转/替换重建索引；版本栅栏丢弃迟到任务结果。
- **UI 交互保留**：工作区侧栏/文件树、dockview 分屏、命令面板、快捷键、右侧检视台、搜索与查找条（per-tab）、图层与调试浮层、明暗主题、插件槽位。
- **访问控制**：`--token` Bearer 令牌、`--read-only` 只读模式、可重复 `--allowed-root` 允许根目录；非回环地址未显式配置 token 时自动生成并打印带 `?token=` 的访问 URL。

### 通过 pip 安装（Linux x86_64 / Windows x64）

```bash
pip install --upgrade loglayer
loglayer --no-browser --port 12345
```

每个平台 wheel 内置对应的原生可执行文件（Linux 为静态 musl 构建，Windows 为 `loglayer.exe`），Python 层只是零依赖启动器，仅要求 Python 3.6+（兼容 CentOS 7 EPEL `python36` 的基础标准库语法）；`pip install` 完成后无需联网下载。开发/离线测试可设置 `LOGLAYER_BIN=/path/to/loglayer` 覆盖内置二进制。旧 Python/FastAPI 实现仅保留在 PyPI 历史版本 `0.5.0`，不再作为当前分发形态。

### 源码运行

要求 Node.js 22.12+ 与 Rust stable：

```bash
npm ci
npm run build
cargo build --release -p loglayer-local --features embed-frontend
./target/release/loglayer --no-browser --port 12345
# 浏览器打开 http://127.0.0.1:12345
```

开发模式（两个终端）：

```bash
cargo run -p loglayer-local -- --no-browser --port 12345
npm run dev     # http://127.0.0.1:3000，RPC 直连本地宿主 127.0.0.1:12345
```

CLI 参数：`--port`、`--host`、`--no-browser`、`--token`、`--read-only`、`--allowed-root`、`--version`、`--help`，以及一个或多个文件/目录路径。选项同时支持 `--参数 值` 与 `--参数=值` 两种写法；未知选项、缺值或非法值（如非数字 `--port`）会输出 `[CLI]` 错误与用法并以退出码 2 终止；`--` 之后全部按路径处理。

### 数据与缓存

- 工作区文档：`<workspace>/.loglayer/workspace.json`（损坏时备份为 `workspace.corrupt.json` 并回退）。
- 结果缓存仅在内存中，按字节预算 LRU 淘汰；设置中的缓存大小/清理与并发线程数通过 RPC `set_cache_config`/`clear_cache`/`set_worker_config` 生效。
- `.gz` 解压产物位于 `.loglayer/decompressed/`（工作区不可写或 `.loglayer` 为符号链接时回退到按用户隔离的安全临时目录）；损坏压缩包报错且无残留。

### 测试与文档

```bash
cargo test --workspace
npm run build && npm run lint && npm run format:check && npm test
npm run e2e                 # 需先安装 pytest/playwright/requests 与 chromium
npm run e2e -- --heavy      # 需先生成 tests/logs/large_test.log
```

- 部署与访问控制：[DEPLOY.md](DEPLOY.md)
- 性能基准：[docs/BENCHMARKS.md](docs/BENCHMARKS.md)
- 图层开发：[docs/LAYER_DEV_GUIDE.md](docs/LAYER_DEV_GUIDE.md)
- 索引优化：[docs/INDEXING_OPTIMIZATION.md](docs/INDEXING_OPTIMIZATION.md)

### 技术栈

- **宿主/引擎**：Rust、Tokio、Axum、Rayon、memmap2、encoding_rs、chardetng、regex、flate2、chrono
- **前端**：React 19、TypeScript、Vite、Tailwind CSS 4、react-virtuoso、dockview、zustand、radix-ui、lucide-react
- **测试**：cargo test、Vitest、Playwright（pytest）
