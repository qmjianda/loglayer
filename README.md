# LogLayer

<p align="center">
  <strong>Analyze GB-scale log files locally.</strong><br>
  Fast navigation, search, and layered analysis for developers and SREs.
</p>

<p align="center">
  <a href="https://github.com/qmjianda/loglayer/actions/workflows/ci.yml"><img src="https://github.com/qmjianda/loglayer/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://img.shields.io/badge/version-0.5.0-blue"><img src="https://img.shields.io/badge/version-0.5.0-blue" alt="Version 0.5.0"></a>
  <a href="https://github.com/qmjianda/loglayer/blob/main/LICENSE"><img src="https://img.shields.io/github/license/qmjianda/loglayer" alt="License"></a>
  <a href="https://github.com/qmjianda/loglayer/releases"><img src="https://img.shields.io/github/v/release/qmjianda/loglayer?display_name=tag" alt="Latest release"></a>
</p>

<p align="center">
  <a href="#english">English</a> · <a href="#chinese">中文</a>
</p>

![LogLayer main view](docs/screenshots/main-view.png)

LogLayer is a local log viewer and analysis tool for developers, SREs, and operations teams. Supported install targets: Windows x64 and Linux x86_64 (CentOS 7 compatible); macOS/arm64 is not supported yet. It indexes local files, renders only the visible rows, searches with the bundled `ripgrep` engine, and applies composable layers without modifying the original log.

> **v0.1.0 is the first public release.** LogLayer runs as a local FastAPI service with a browser UI. The old embedded desktop shell is no longer part of the application.

<a name="english"></a>
## English

### What is included

- **Large-file navigation**: line-offset indexing backed by `mmap`, with virtualized rendering in the browser.
- **Compressed logs (`.gz`)**: gzip-compressed logs are decompressed on open into a workspace cache (`.loglayer/decompressed/`) and indexed read-only; encoding detection, JSON Lines, search, layers, statistics, export, and bookmarks work as usual, while live file watch reports unavailable.
- **Current-file search**: text, regular expression, case-sensitive, and whole-word search powered by `ripgrep`.
- **Two search modes**: highlight matches or filter out non-matching rows.
- **Layered analysis**: built-in filtering, level, range, time, relative-time, transform, highlight, row-background, and bookmark capabilities.
- **JSON Lines analysis**: JSON object lines are detected automatically, highlighted by key/value in visible rows, and can be filtered with the JSON Lines field filter layer (dot paths, literal dotted keys such as `k8s.pod`, array indices, equals/contains/regex/exists/gt/lt). Fields sampled from the file appear as one-click filter chips in the inspector, with an adjacent quick-highlight action that creates a prefilled JSON Lines field highlight layer; each field also carries up to five sampled top values that expand into one-click `equals` filters. Scope is limited to single-line JSON objects; multi-line pretty-printed JSON does not match (convert with `jq -c . input.json > output.jsonl`); no JSONPath, field inverted index, or cross-file aggregation.
- **Bookmarks and annotations**: mark rows, add comments, jump between bookmarks, and export bookmark JSON from the command palette.
- **File watching**: polls the active file for changes and incrementally indexes appended content; truncation, replacement, or rotation triggers a rebuild. A follow toggle and new-content prompt keep you at the tail only when you choose.
- **Workspace persistence**: restore files, open/closed state, layers, bookmarks, and editor layout for a workspace.
- **Plugin slots**: trusted plugins can register layers and widgets through the documented plugin contract.
- **Local API**: FastAPI REST endpoints, WebSocket signals, and automatic API docs at `/docs`.

### Screenshots

| Log viewer | Search and highlight |
| --- | --- |
| ![Main log viewer](docs/screenshots/main-view.png) | ![Search highlighting](docs/screenshots/search-highlight.png) |

| Layers panel | Diagnostics overlay |
| --- | --- |
| ![Layers panel](docs/screenshots/layers-panel.png) | ![Debug overlay](docs/screenshots/debug-overlay.png) |

### Quick start

#### Option 1: uv / pipx (recommended)

Requires Python 3.10+. `uv` can install Python automatically:

```bash
uvx loglayer
# or
pipx install loglayer
loglayer
```

`loglayer` starts the local service, opens the browser, and accepts `--port`, `--host`, `--no-browser`, and optional file/folder paths. Multiple files are all opened; folders select the workspace. If a LogLayer instance is already running on the target port, the paths are forwarded to it instead of being ignored:

```bash
loglayer path/to/app.log path/to/other.log
loglayer path/to/log-directory
loglayer --no-browser --port 12345
```

Access control is optional and off by default on loopback: `--token <token>` / `LOGLAYER_TOKEN` enables Bearer-token auth, `--read-only` / `LOGLAYER_READ_ONLY=1` rejects explicit write APIs, and repeatable `--allowed-root DIR` / `LOGLAYER_ALLOWED_ROOTS` restricts file access to those directories. Binding a non-loopback `--host` without a token automatically generates one and prints a `?token=` access URL.

#### Option 2: Docker

```bash
docker run --rm -p 12345:12345 -v "$PWD:/workspace" ghcr.io/qmjianda/loglayer:latest
```

Open <http://127.0.0.1:12345>. Only files mounted into the container are visible.

#### Option 3: From source (development)

Requirements: Node.js 22.12+ and Python 3.10+.

```bash
git clone https://github.com/qmjianda/loglayer.git
cd loglayer
python -m venv .venv
source .venv/bin/activate        # Windows: .venv\Scripts\activate
pip install -e ".[dev]"
npm ci
```

Terminal 1:

```bash
loglayer --no-browser
```

Terminal 2:

```bash
npm run dev
```

Open <http://127.0.0.1:3000>. The backend also accepts one or more file/folder paths:

```bash
loglayer path/to/app.log path/to/other.log
loglayer path/to/log-directory
```

Opening files makes their parent directory the workspace; opening a folder selects the workspace without loading every file. When an instance is already running, paths are forwarded to it and applied when the frontend is ready.

#### Option 4: Build a wheel locally

```bash
python tools/build_release.py
pip install dist_release/loglayer-*.whl
```

`tools/build_release.py` builds the frontend, bundles the current platform's `ripgrep` and licenses, creates a platform wheel (`win_amd64` or `manylinux_2_17_x86_64`), and runs a clean-environment + real-browser smoke test. Publishing is handled by the tag-driven GitHub Actions release workflow (PyPI + GHCR).

For CentOS 7 / air-gapped Linux, `python tools/build_offline_bundle.py` produces `LogLayer-<version>-centos7-x86_64-offline.tar.gz`, containing a glibc 2.17-compatible standalone Python 3.12, all dependency wheels, and the static `rg`; runtime needs no network or system Python.

### Basic workflow

1. Open the **Workspace** view and open a log file or folder.
2. Wait for indexing to complete. The status bar shows indexing, searching, and processing state.
3. Use **Search** or `Ctrl/Cmd + F` to find text in the active file. Toggle highlight/filter mode in the editor find bar.
4. Use the right inspector to add, configure, reorder, enable, disable, or remove layers.
5. Click the line-number gutter to add a bookmark. Add a comment from the bookmark popover.
6. Use **Help** for the in-app guide, the status bar keyboard button for the shortcut reference, and `Ctrl/Cmd + Shift + P` for the command palette.

### Built-in layers

| Group | Built-in capability | Behavior |
| --- | --- | --- |
| Processing | Filter | Text/regex filtering with optional invert mode |
| Processing | Level | Filter `INFO`, `WARN`, `ERROR`, `DEBUG`, `TRACE`, or `FATAL` rows |
| Processing | Range | Keep an inclusive line-number range |
| Processing | Time range | Filter using a custom timestamp pattern and format |
| Processing | Time range filter | Filter common timestamp formats, including ISO and Unix time |
| Processing | Relative time filter | Keep logs from the last N minutes, hours, or days |
| Transform | Replace | Regex replacement in the displayed pipeline result; source remains unchanged |
| Rendering | Highlight | Color matching text |
| Rendering | Row background | Tint matching rows |
| System | Bookmarks | Mark and annotate physical log rows |

Layer availability can be extended by trusted plugins. See [docs/LAYER_DEV_GUIDE.md](docs/LAYER_DEV_GUIDE.md) for the developer contract.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl/Cmd + F` | Open or focus the current panel's find bar |
| `F3` / `Shift + F3` | Next / previous search match |
| `Ctrl/Cmd + G` | Go to line |
| `F2` / `Shift + F2` | Next / previous bookmark |
| `Ctrl/Cmd + \` / `Ctrl/Cmd + Shift + \` | Split right / down |
| `Alt + W` | Close the active log panel |
| `Ctrl/Cmd + B` | Toggle the left sidebar |
| `Ctrl/Cmd + J` | Toggle the right inspector |
| `Ctrl/Cmd + =` / `-` / `0` | Zoom in / out / reset log font size |
| `Ctrl/Cmd + O` / `Ctrl/Cmd + Shift + O` | Open file/folder picker / folder picker |
| `F1` or `Ctrl/Cmd + Shift + P` | Open the command palette |
| `Ctrl/Cmd + Shift + F` | Search the whole workspace |
| `Ctrl/Cmd + Alt + T` | Reopen the most recently closed tab |
| `?` | Open the searchable keyboard shortcut panel |
| `Ctrl/Cmd + Shift + T` | Start or stop file watching |
| `Ctrl/Cmd + Shift + H` | Highlight selected text |
| `Ctrl/Cmd + Shift + D` | Open diagnostics |
| `Ctrl/Cmd + ,` | Open settings |
| `Ctrl/Cmd + Z`, `Ctrl/Cmd + Shift + Z` | Undo / redo layer operations |
| `Alt + C / W / R` | Toggle case / whole-word / regex search options |

Use the filter bar above the editor to review and remove active filters; filter by level via adding a Level layer. Recent files and tab watch/filter badges are available in the workspace sidebar. Export the filtered view as TXT/JSON/CSV from the command palette. Right-click a tab for split, copy-path, close, close-others, and close-all actions; right-click a log row to copy the selection, full line, or line with number, highlight, filter, expand JSON, or bookmark it. The file tree context menu can open, copy paths, refresh, close, or remove history entries. Clicking an existing bookmark opens its comment popover; search results paginate on demand and highlight matches.

### Workspace data and settings

When a workspace is selected, LogLayer stores workspace state under the workspace directory:

- `.loglayer/workspace.db`: file history, open state, layers, bookmarks, and editor layout.
- `.loglayer/cache.db`: line-offset index cache, controlled by the cache-size setting.
- Browser `localStorage`: application settings, search history, and layer presets.

The cache can be resized or cleared from **Settings → Advanced**. Clearing the cache does not delete workspace state.

### API and deployment

The backend defaults to `127.0.0.1:12345` and the development frontend defaults to `127.0.0.1:3000`.

- OpenAPI/Swagger UI: <http://127.0.0.1:12345/docs>
- ReDoc: <http://127.0.0.1:12345/redoc>
- REST base path: `/api`
- WebSocket: `/ws`
- Diagnostics: `/api/diagnostics`

The default loopback host has no authentication for zero-config local use. Use `--token <token>` (or `LOGLAYER_TOKEN`) to require `Authorization: Bearer <token>` on `/api/*` (only `/api/version` stays public) and `?token=<token>` on `/ws`. When binding a non-loopback host without an explicit token, LogLayer generates a random token and prints a URL containing `?token=`. Use `--read-only` (or `LOGLAYER_READ_ONLY=1`) to reject explicit write APIs — export to file, workspace/bookmark persistence and cache administration — with HTTP 403. Repeatable `--allowed-root DIR` (or path-separator-separated `LOGLAYER_ALLOWED_ROOTS`) restricts filesystem APIs to resolved real paths inside those roots; out-of-root and symlink-escaping paths return 403. When the frontend is opened with `?token=`, it stores the token in sessionStorage for that tab and removes it from the address bar. Internal `.loglayer` index/cache databases are still maintained automatically in read-only mode.

### Performance and limitations

- The UI renders visible rows virtually, but the complete line-offset index still consumes memory proportional to the number of lines.
- The bundled `ripgrep` binary is required for search, filtering, and the backend pipeline. In a source checkout, keep `bin/` or provide `rg` on `PATH`.
- Common encodings (UTF-8, UTF-16 LE/BE, GBK, GB18030, Big5, Shift_JIS, EUC-JP/KR, Windows-1252/1251) are detected automatically and can be switched manually from the status bar encoding selector; decoding, search, filtering, statistics, time indexing, export, and file watching all use the selected encoding.
- **Invalid/corrupt text logs**: valid files open directly with no prompt. Files with undecodable bytes or decoded NULs are rejected on open/encoding switch with HTTP 422 `{ok:false, code, status, inspection}` (binary files are rejected without conversion; a wrong manual encoding reports candidates and prefers switching). The browser shows an accessible dialog with an escaped text preview; nothing is requested or written until the user confirms. Confirming creates a strict UTF-8, no-BOM, no-NUL derived copy in the workspace `.loglayer/converted/` directory (or a managed temp directory when unwritable) using policy `replace-invalid-nul-v1` (invalid byte → `U+FFFD`, decoded NUL → `U+2400`). The source file is never modified; conversion is bound to the confirmed `snapshot`/`cutoffByte` (later appends are truncated; rewrites/truncation/replacement fail with `source_changed`), publishes atomically with a `.log.json` sidecar record, and cleans temp/orphan files on failure/cancel/startup. Conversion and cancellation are blocked with HTTP 403 in read-only mode and obey allowed-root checks; non-interactive CLI exits non-zero with the error code and never converts automatically. Opened derived files show a converted badge with their source and are read-only snapshots (not source-watched). See [docs/INVALID_LOG_FILE_CONVERSION.md](docs/INVALID_LOG_FILE_CONVERSION.md) for the API schema, record format, and test traceability.
- File watching polls metadata every 1.2 seconds. Appends are indexed incrementally; truncation, replacement, or rotation triggers a rebuild.
- `.gz` files are read-only snapshots: the first open decompresses them into `.loglayer/decompressed/` (falling back to the system temp directory if the workspace is not writable) and later opens reuse the cache until the source file changes. Live watching is unavailable for compressed files; reopen to pick up updates.
- Large-file performance depends on disk speed, CPU, available memory, file encoding, and the complexity of regex/layer rules.

### Benchmarks

The committed [benchmark report](docs/BENCHMARKS.md) records reproducible reference measurements against a 1.3GB log fixture on Linux:

| Operation | Result |
| --- | ---: |
| Threaded mmap line indexing | 4.265 s |
| `re.finditer` line indexing | 2.746 s |
| `ripgrep` search for `ERROR` | 1.015 s |

These are reference measurements, not a promise for every machine. Run the release checks on the target platform before publishing an artifact.

### Development and release checks

```bash
python3 -m pytest -q
ruff check backend tests
npm test
npm run lint
npm run format:check
npm run build
npm run e2e:env
```

The default e2e suite is run with `npm run e2e`; the heavy 1.3GB suite is optional and requires the generated fixture described in [AGENTS.md](AGENTS.md).

### Tech stack

- **Backend**: Python 3.10+, FastAPI, Uvicorn, WebSockets, `mmap`, SQLite, ripgrep
- **Frontend**: React 19, TypeScript, Vite, Tailwind CSS 4, react-virtuoso, Dockview

### Contributing

Issues and pull requests are welcome. For performance issues, include file size, line count, operating system, available memory, and the exact workflow or command used to reproduce the problem.

LogLayer is released under the [MIT License](LICENSE).

---

<a name="chinese"></a>
## 中文

LogLayer 是一款运行在本机的浏览器日志查看与分析工具，面向开发者、SRE 和运维人员。 当前支持 Windows x64 与 Linux x86_64（含 CentOS 7）；macOS/arm64 暂不支持。它为本地日志建立行偏移索引，使用虚拟化渲染显示可视行，通过随包提供的 `ripgrep` 搜索，并用可组合图层完成过滤、转换和视觉标记；原始日志不会被修改。

> **v0.1.0 是首个公开版本。** 当前产品形态是“本地 FastAPI 服务 + 浏览器前端”，已移除内嵌桌面壳，不再提供独立的内嵌窗口模式。

### 当前版本包含的能力

- **大文件导航**：基于 `mmap` 的行偏移索引和浏览器虚拟化渲染。
- **压缩日志（`.gz`）**：首次打开时流式解压到工作区缓存（`.loglayer/decompressed/`）并只读索引；编码检测、JSON Lines、搜索、图层、统计、导出与书签等能力保持一致，实时文件监视返回不可用。
- **当前文件搜索**：支持普通文本、正则、区分大小写和全字匹配，搜索引擎为 `ripgrep`。
- **两种搜索模式**：高亮匹配项，或过滤掉不匹配行。
- **图层分析**：内置过滤、等级、范围、时间、相对时间、替换、高亮、行背景和书签能力。
- **JSON Lines 分析**：自动识别 JSON 对象行（采样前 200 个非空行，≥80% 为对象），在可见行按 key/value 着色，并提供“JSON Lines 字段过滤”图层（点路径/字面点号键（如 `k8s.pod`）/数组下标 + 等于/包含/正则/存在/大于/小于）；右侧操作台列出采样字段，点击即可生成过滤图层，点击相邻高亮按钮可一键生成预填字段的“JSON Lines 字段高亮”图层；每个字段还附带最多 5 个高频候选值，展开后点击即可生成等于过滤。非目标：完整 JSONPath、字段倒排索引、跨文件字段聚合。多行格式化 JSON 文档不会被匹配，可先用 `jq -c . input.json > output.jsonl` 转为 JSON Lines 后再打开。
- **书签与标注**：标记日志行、添加备注、在书签之间跳转，并通过命令面板导出 JSON。
- **文件监视**：开启后增量读取本地日志。查看历史时保留阅读位置；开启“自动跟随”且停在末尾时，新可见行会自动进入视口。“回到末尾”只跳转一次，不改变跟随开关。
- **工作区持久化**：恢复文件、打开状态、图层、书签和编辑器布局。
- **插件槽位**：受信任插件可以根据插件契约注册图层和状态栏挂件。
- **本地 API**：FastAPI REST 接口、WebSocket 信号，以及 `/docs` 自动 API 文档。

### 截图

| 日志主界面 | 搜索与高亮 |
| --- | --- |
| ![日志主界面](docs/screenshots/main-view.png) | ![搜索高亮](docs/screenshots/search-highlight.png) |

| 图层面板 | 诊断浮层 |
| --- | --- |
| ![图层面板](docs/screenshots/layers-panel.png) | ![诊断浮层](docs/screenshots/debug-overlay.png) |

### 快速开始

#### 方式一：uv / pipx（推荐）

需要 Python 3.10+；`uv` 可自动安装 Python：

```bash
uvx loglayer
# 或
pipx install loglayer
loglayer
```

`loglayer` 会启动本地服务并自动打开浏览器，支持 `--port`、`--host`、`--no-browser` 以及可选的文件/文件夹路径。多个文件会全部打开，文件夹会切换工作区；若目标端口已有 LogLayer 实例在运行，路径会转发给该实例生效而不是被忽略：

```bash
loglayer path/to/app.log path/to/other.log
loglayer path/to/log-directory
loglayer --no-browser --port 12345
```

访问控制为可选能力，回环地址默认关闭：`--token <token>` / `LOGLAYER_TOKEN` 启用 Bearer 令牌鉴权，`--read-only` / `LOGLAYER_READ_ONLY=1` 拒绝显式写入类 API，可重复的 `--allowed-root DIR` / `LOGLAYER_ALLOWED_ROOTS` 将文件访问限制在这些目录内。非回环 `--host` 且未配置令牌时会自动生成令牌并打印带 `?token=` 的访问地址。

#### 方式二：Docker

```bash
docker run --rm -p 12345:12345 -v "$PWD:/workspace" ghcr.io/qmjianda/loglayer:latest
```

打开 <http://127.0.0.1:12345>。Docker 模式只能访问挂载到容器内的文件。

#### 方式三：源码运行（开发）

环境要求：Node.js 22.12+、Python 3.10+。

```bash
git clone https://github.com/qmjianda/loglayer.git
cd loglayer
python -m venv .venv
source .venv/bin/activate        # Windows: .venv\Scripts\activate
pip install -e ".[dev]"
npm ci
```

终端 1：

```bash
loglayer --no-browser
```

终端 2：

```bash
npm run dev
```

打开 <http://127.0.0.1:3000>。后端也支持传入一个或多个文件/文件夹：

```bash
loglayer path/to/app.log path/to/other.log
loglayer path/to/log-directory
```

传入文件时，其父目录会成为工作区；传入文件夹时只选择工作区，不会自动打开全部文件；已有实例运行时路径会转发给该实例并在前端就绪后生效。

#### 方式四：本地构建 wheel

```bash
python tools/build_release.py
pip install dist_release/loglayer-*.whl
```

`tools/build_release.py` 会构建前端、打包当前平台的 `ripgrep` 与许可证、生成平台 wheel（`win_amd64` 或 `manylinux_2_17_x86_64`），并在干净环境做启动与真实浏览器冒烟测试。正式发布由 tag 触发的 GitHub Actions 完成（PyPI + GHCR）。

CentOS 7 / 内网 Linux 可运行 `python tools/build_offline_bundle.py` 生成 `LogLayer-<version>-centos7-x86_64-offline.tar.gz`：内含 glibc 2.17 兼容的独立 Python 3.12、全部依赖 wheel 和静态 `rg`，目标机无需网络或系统 Python。

### 基本使用流程

1. 打开左侧的**工作区**视图，选择日志文件或文件夹。
2. 等待索引完成；底部状态栏会显示索引、搜索和处理状态。
3. 使用**搜索**视图或 `Ctrl/Cmd + F` 搜索当前文件，在编辑器查找条切换高亮/过滤模式。
4. 在右侧操作台添加、配置、排序、启用、禁用或删除图层。
5. 点击日志行号区域添加书签，在书签弹窗中添加备注。
6. 左侧**帮助**视图查看本手册，底部键盘按钮查看快捷键，`Ctrl/Cmd + Shift + P` 打开命令面板。

### 内置图层

| 分组 | 内置能力 | 行为 |
| --- | --- | --- |
| 处理 | 过滤图层 | 文本/正则过滤，可启用排除模式 |
| 处理 | JSON Lines 字段过滤 | 按 JSON 字段路径（如 `context.user.id`、`k8s.pod`、`items.0.id`）与值筛选行；仅支持单行 JSON 对象，非 JSON 行不匹配 |
| 处理 | 等级图层 | 过滤 `INFO`、`WARN`、`ERROR`、`DEBUG`、`TRACE`、`FATAL` |
| 处理 | 范围图层 | 保留包含起止行号的范围 |
| 处理 | 自定义时间范围 | 使用自定义时间正则和 strptime 格式筛选，起止留空不限 |
| 处理 | 时间范围过滤 | 自动识别或按 ISO、标准格式、Unix 时间戳筛选，起止留空不限 |
| 处理 | 相对时间过滤 | 保留最近 N 分钟、小时或天的日志 |
| 转换 | 替换图层 | 按字面量/正则、大小写与整词开关替换视图文本，支持 `$1` 捕获引用，源文件不变 |
| 显示 | 高亮图层 | 为匹配文本着色 |
| 显示 | JSON Lines 字段高亮 | 按 JSON 字段条件（等于/包含/正则/存在/大于/小于）给整行着色，仅计算可见行；仅支持单行 JSON 对象 |
| 显示 | 行背景图层 | 为匹配行设置背景色 |
| 系统 | 书签 | 标记和标注物理日志行 |

受信任插件可以扩展图层和状态栏挂件，开发者请阅读 [docs/LAYER_DEV_GUIDE.md](docs/LAYER_DEV_GUIDE.md)。

### 快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl/Cmd + F` | 打开或聚焦当前面板查找条 |
| `F3` / `Shift + F3` | 下一个 / 上一个搜索匹配 |
| `Ctrl/Cmd + G` | 跳转到行 |
| `F2` / `Shift + F2` | 下一个 / 上一个书签 |
| `Ctrl/Cmd + \` / `Ctrl/Cmd + Shift + \` | 向右 / 向下分屏 |
| `Alt + W` | 关闭当前日志面板 |
| `Ctrl/Cmd + B` | 切换左侧边栏 |
| `Ctrl/Cmd + J` | 切换右侧检视面板 |
| `Ctrl/Cmd + =` / `-` / `0` | 放大 / 缩小 / 重置日志字体 |
| `Ctrl/Cmd + O` / `Ctrl/Cmd + Shift + O` | 打开文件/文件夹选择器 / 文件夹选择器 |
| `F1` 或 `Ctrl/Cmd + Shift + P` | 打开命令面板 |
| `Ctrl/Cmd + Shift + F` | 搜索整个工作区 |
| `Ctrl/Cmd + Alt + T` | 重新打开最近关闭的标签 |
| `?` | 打开可搜索的快捷键面板 |
| `Ctrl/Cmd + Shift + T` | 开始或停止文件监视 |
| `Ctrl/Cmd + Shift + H` | 高亮选中文本 |
| `Ctrl/Cmd + Shift + D` | 打开诊断浮层 |
| `Ctrl/Cmd + ,` | 打开设置 |
| `Ctrl/Cmd + Z`、`Ctrl/Cmd + Shift + Z` | 撤销 / 重做图层操作 |
| `Alt + C / W / R` | 查找框内切换大小写 / 全字 / 正则搜索选项 |

编辑器上方会汇总当前搜索/图层过滤条件并可逐项移除；按等级过滤可通过添加等级图层实现。侧栏提供最近文件，标签会显示监视/过滤状态；命令面板可导出当前过滤视图为 TXT/JSON/CSV。标签页右键提供向右/向下分屏、复制文件路径、关闭、关闭其他和关闭全部；日志行右键提供复制选中内容、复制整行、复制整行（含行号）、高亮、过滤、展开 JSON 和书签操作。文件树右键可打开、复制路径、刷新、关闭文件或从历史移除。点击已有书签会打开注释浮层；搜索结果按需分页并高亮命中文本。

### 工作区数据与设置

选择工作区后，LogLayer 会在工作区目录下保存：

- `.loglayer/workspace.db`：文件历史、打开状态、图层、书签和编辑器布局。
- `.loglayer/cache.db`：行偏移索引缓存，可在设置中调整上限。
- 浏览器 `localStorage`：应用设置、搜索历史和图层预设。

在**设置 → 高级**中可以调整或清空缓存；清空缓存不会删除工作区配置。

### API 与部署

后端默认监听 `127.0.0.1:12345`，开发前端默认监听 `127.0.0.1:3000`。

- OpenAPI/Swagger：<http://127.0.0.1:12345/docs>
- ReDoc：<http://127.0.0.1:12345/redoc>
- REST 基础路径：`/api`
- WebSocket：`/ws`
- 诊断接口：`/api/diagnostics`

回环地址默认不启用认证以便零配置使用。设置 `--token <token>`（或 `LOGLAYER_TOKEN`）后，`/api/*` 需要 `Authorization: Bearer <token>`（仅 `/api/version` 保持公开），`/ws` 需要 `?token=<token>`。绑定非回环地址且未显式配置令牌时会自动生成随机令牌并打印带 `?token=` 的访问 URL。`--read-only`（或 `LOGLAYER_READ_ONLY=1`）会以 HTTP 403 拒绝导出到文件、工作区/书签持久化写入与缓存管理类 API。可重复的 `--allowed-root DIR`（或使用路径分隔符连接的 `LOGLAYER_ALLOWED_ROOTS`）会把文件系统 API 限制在白名单根目录解析后的真实路径内，越界及符号链接逃逸返回 403。前端通过 `?token=` 打开时会把令牌保存到当前标签页的 sessionStorage 并立即从地址栏移除。只读模式下内部 `.loglayer` 索引/缓存数据库仍会自动维护。

### 性能与已知限制

- 日志视图使用虚拟化渲染，但完整行偏移索引仍会按行数占用内存。
- 搜索、过滤和后端管线依赖 `ripgrep`。源码运行请保留 `bin/`，或确保系统 `PATH` 中存在 `rg`。
- 自动检测常见编码（UTF-8、UTF-16 LE/BE、GBK、GB18030、Big5、Shift_JIS、EUC-JP/KR、Windows-1252/1251）；可在状态栏编码控件中手动切换或恢复自动检测，读取、搜索、过滤、统计、时间索引、导出与文件监视均使用所选编码。
- **非法/损坏文本日志**：合法文件直接打开不弹提示。含非法字节或解码 NUL 的文件在打开/切换编码时返回 HTTP 422 `{ok:false, code, status, inspection}`（二进制拒绝且不转换；手动选错编码返回候选编码并优先提示切换）。前端展示可访问确认框与转义后的文本预览，用户确认前不发起转换请求也不写文件。确认后按 `replace-invalid-nul-v1` 策略（非法字节 → `U+FFFD`，解码 NUL → `U+2400`）在源目录 `.loglayer/converted/`（不可写时回退受管临时目录）原子生成严格合法、无 BOM、无 NUL 的 UTF-8 派生副本，并写入 `.log.json` 转换记录；原文件永不修改。转换绑定确认快照与截止字节（后续追加不进入派生文件；改写/截断/替换以 `source_changed` 拒绝），失败/取消/启动时清理临时与孤儿文件。只读模式拒绝转换与取消（HTTP 403），并遵守 `--allowed-root` 白名单；非交互 CLI 遇到非法文件以稳定错误码非零退出且不自动转换。打开派生文件显示“已转换 · 来源”标记，作为只读快照不监视源文件后续变化。接口 schema、记录格式与规格场景测试追踪见 [docs/INVALID_LOG_FILE_CONVERSION.md](docs/INVALID_LOG_FILE_CONVERSION.md)。
- JSON Lines 仅支持单行 JSON 对象：JSON Lines 字段过滤在后端按行解析（非 JSON 行、非法 JSON 行与缺失字段不匹配），多行格式化 JSON 文档不会被匹配，可先执行 `jq -c . input.json > output.jsonl` 转换；结构化渲染只处理当前可见行；不支持完整 JSONPath、字段倒排索引或跨文件字段聚合。
- 文件监视每 1.2 秒轮询一次；追加内容会增量索引，轮转、截断或替换时重建行索引；文件暂不可读时保留可用的上次结果并重试。轮转后无法验证的旧书签不再标记或导航到新内容。
- `.gz` 文件为只读快照：首次打开会解压到 `.loglayer/decompressed/`（工作区不可写时回退系统临时目录），源文件不变时复用缓存，变化后重新解压并清理旧缓存。压缩日志不支持实时监视，需重新打开以获取更新。
- 大文件性能受磁盘、CPU、可用内存、编码以及正则/图层复杂度影响。

### 性能基准

提交到仓库的[基准报告](docs/BENCHMARKS.md)记录了 Linux 环境 1.3GB 日志文件的参考数据：

| 操作 | 结果 |
| --- | ---: |
| 多线程 mmap 行索引 | 4.265 秒 |
| `re.finditer` 行索引 | 2.746 秒 |
| 使用 `ripgrep` 搜索 `ERROR` | 1.015 秒 |

这些是参考环境数据，不代表所有机器都能达到相同结果。发布前请在目标平台执行检查并验证对应产物。

### 开发与发布检查

```bash
python3 -m pytest -q
ruff check backend tests
npm test
npm run lint
npm run format:check
npm run build
npm run e2e:env
```

默认端到端测试使用 `npm run e2e`；1.3GB 重型测试需要按 [AGENTS.md](AGENTS.md) 的说明生成测试文件。

### 技术栈

- **后端**：Python 3.10+、FastAPI、Uvicorn、WebSocket、`mmap`、SQLite、ripgrep
- **前端**：React 19、TypeScript、Vite、Tailwind CSS 4、react-virtuoso、Dockview

### 参与贡献

欢迎提交 Issue 和 Pull Request。提交性能问题时，请附上文件大小、行数、操作系统、可用内存以及完整复现流程。

LogLayer 使用 [MIT License](LICENSE) 发布。
