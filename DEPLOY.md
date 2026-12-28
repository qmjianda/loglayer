# LogLayer 部署指南

LogLayer 现在是 **Rust 本地宿主 + 内嵌前端静态资源的单二进制**，浏览器访问本地 HTTP 服务，不再需要 Python 后端、ripgrep 或 SQLite。

## 支持平台

- Linux x86_64
- Windows x64
- macOS/arm64 暂未构建发布

## 构建与运行

要求：Node.js 22.12+、Rust stable（cargo/rustc）。

```bash
npm ci
npm run build
cargo build --release -p loglayer-local --features embed-frontend
./target/release/loglayer --no-browser --port 12345
```

或一键脚本（Linux/带 bash 环境）：

```bash
bash scripts/build-release.sh
# 输出：dist_release/loglayer-<version>-linux-x86_64
```

`--features embed-frontend` 会把 `dist/` 内所有前端资源编译进二进制；运行时可在任意目录启动，不需要 `dist/`。
开发模式不启用该 feature 时，仍可从 `dist/` 或 `dist/` 相邻目录加载前端。

常用参数：

```bash
loglayer path/to/log-directory     # 启动后在工作区打开路径
loglayer path/to/app.log           # 打开文件；多个路径均可
loglayer --port 12346              # 监听端口（默认 12345）
loglayer --host 0.0.0.0            # 非回环地址（自动生成 token 并打印 URL）
loglayer --no-browser              # 服务器/容器模式
loglayer --token my-secret         # 启用 Bearer 令牌鉴权（或 LOGLAYER_TOKEN）
loglayer --read-only               # 拒绝显式写入 API（或 LOGLAYER_READ_ONLY=1）
loglayer --allowed-root /data      # 限制路径 API 到指定根目录（可重复；或 LOGLAYER_ALLOWED_ROOTS）
loglayer --version
loglayer --help
```

默认地址：<http://127.0.0.1:12345>。开发模式前端：`npm run dev` 访问 <http://127.0.0.1:3000>，浏览器直连宿主 `/rpc`（`127.0.0.1:12345`）。

## Docker

```bash
docker build -t loglayer .
docker run --rm -p 12345:12345 -v "$PWD:/workspace" loglayer
```

镜像以多阶段构建：Node 构建前端 → Rust 内嵌编译单二进制 → Debian slim 运行时；容器内以非 root 用户运行。非回环绑定未显式给 `--token` 时会自动生成 token 并打印在启动日志中。

## 访问控制

- **令牌认证**：`--token` 或 `LOGLAYER_TOKEN`。启用后 `/rpc` WebSocket 连接必须携带 `?token=<token>`；`/health` 保持公开用于端口/平台探测。
- **非回环自动令牌**：`--host 0.0.0.0` 等非回环地址未配置 token 时，自动生成随机 token 并打印带 `?token=` 的访问 URL。
- **只读模式**：RPC 层拒绝导出到文件、工作区/书签写入、缓存/并发配置等显式写入命令（返回 `unauthorized` 结构化错误）；查询/读取命令不受影响。
- **允许根目录**：所有路径类 RPC 命令（打开文件、列目录、工作区路径、工作区搜索、导出输出路径等）解析真实路径后必须位于允许根目录内，越界与符号链接逃逸被拒绝。

前端从 URL `?token=` 读取令牌后存入当前标签页 sessionStorage 并从地址栏移除；RPC WebSocket 握手自动附带 `?token=`。

## 数据与缓存

- 工作区文档保存在 `<workspace>/.loglayer/workspace.json`（单写者防抖/原子替换，损坏时备份为 `workspace.corrupt.json` 并回退空文档）。
- 查询结果缓存仅在内存中，按字节预算 LRU 淘汰；设置里的缓存大小/清理/并发线程数通过 RPC `set_cache_config`/`clear_cache`/`set_worker_config` 生效，不写磁盘派生索引。
- `.gz` 文件按需解压到 `.loglayer/decompressed/`（不可写时回退系统临时目录），损坏压缩包返回错误且不残留临时文件。

## 发布

- GitHub Actions 在 tag `v*` 触发 `.github/workflows/release.yml`：Linux（`x86_64-unknown-linux-musl` 静态构建）/Windows 分别构建内嵌前端单二进制并运行冒烟，创建 GitHub Release 附带二进制与 `SHA256SUMS`，同时构建并推送 `ghcr.io/<owner>/loglayer` 镜像。
- PyPI 分发（`pip install --upgrade loglayer`）：每个平台 wheel 内置对应的原生单二进制与零依赖启动器：
  - Linux x86_64：`loglayer-<version>-py3-none-manylinux_2_17_x86_64.whl`（musl 静态二进制）
  - Windows x64：`loglayer-<version>-py3-none-win_amd64.whl`（内置 `loglayer.exe`）
  - 启动器最低要求 Python 3.6（兼容 CentOS 7 EPEL python36；纯标准库、无第三方依赖），`Requires-Python: >=3.6`；CI 通过 `python:3.6-slim` 校验导入/执行。
  - 使用 `python3 tools/build_pip_wheel.py --platform linux|windows --binary <path> --outdir dist_pypi` 构建；可执行文件支持哪些平台，发布矩阵就构建哪些平台 wheel；不提供 sdist。
  - PyPI 发布必须经用户明确同意；tag `v*` 默认只发布 GitHub Release（含 `SHA256SUMS`）与 Docker 镜像，不自动构建/上传 PyPI。获同意后通过 `workflow_dispatch` + `publish_pypi=true` 手动触发 Python wheel 构建并发布到 PyPI（PyPI trusted publishing，GitHub environment `pypi`）。
  - 启动器优先执行 `LOGLAYER_BIN` 指定路径（本地开发/离线），否则执行包内 `_bin/` 二进制并透传参数/退出码。
- 版本同步：`python3 tools/release.py --check` / `--version X.Y.Z` 同步 `package.json`、`package-lock.json`、`Cargo.toml`、`Cargo.lock`、`python/loglayer/__init__.py`、README badge 与 AGENTS 当前版本。
