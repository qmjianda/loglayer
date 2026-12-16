# LogLayer 部署指南

LogLayer 以“本地 Python 服务 + 浏览器 UI”运行，推荐通过 PyPI 或 Docker 安装；源码运行仅用于开发。

## 0. 支持平台

- Windows x64
- Linux x86_64（manylinux_2_17，兼容 CentOS 7）
- 暂不支持 macOS、Linux arm64；CentOS 7 使用下方离线包（内置独立 Python 3.12，无需系统 Python）。

## 1. 安装方式

### A. uv / pipx（推荐）

```bash
uvx loglayer
# 或
pipx install loglayer
loglayer
```

`loglayer` 启动服务并自动打开浏览器。常用参数：

```bash
loglayer path/to/log-directory   # 启动后打开指定工作区
loglayer --port 12346            # 指定端口（占用时自动换端口）
loglayer --no-browser            # 服务器/容器模式，不打开浏览器
loglayer --host 0.0.0.0          # 允许外部访问（未配置令牌时自动生成并打印带 token 的 URL）
loglayer --token my-secret       # 启用 Bearer 令牌鉴权（或 LOGLAYER_TOKEN）
loglayer --read-only             # 拒绝导出/工作区/书签/缓存管理等显式写入 API（或 LOGLAYER_READ_ONLY=1）
loglayer --allowed-root /data    # 限制可访问目录（可重复；或 LOGLAYER_ALLOWED_ROOTS）
loglayer --version
```

默认地址：<http://127.0.0.1:12345>。若端口已被另一个 LogLayer 实例占用，会直接打开该实例；被其他程序占用时会选择空闲端口并打印实际地址。

### B. Docker

```bash
docker run --rm -p 12345:12345 -v "$PWD:/workspace" ghcr.io/qmjianda/loglayer:latest
```

打开 <http://127.0.0.1:12345>。容器内只能访问挂载进 `/workspace` 的文件。

### C. 源码运行（开发）

```bash
python -m venv .venv
source .venv/bin/activate        # Windows: .venv\Scripts\activate
pip install -e ".[dev]"
npm ci

loglayer --no-browser            # 终端 1
npm run dev                      # 终端 2
```

开发前端地址：<http://127.0.0.1:3000>。

## 1.5 CentOS 7 / 内网离线包

在联网的 Linux x86_64 机器构建：

```bash
python tools/build_release.py                 # 先生成 manylinux_2_17 wheel
python tools/build_offline_bundle.py          # 下载 Python 3.12 + 依赖 wheel 并打包
```

产物：`dist_offline/LogLayer-<version>-centos7-x86_64-offline.tar.gz`。

目标机解压后：

```bash
sha256sum -c LogLayer-*-centos7-x86_64-offline.tar.gz.sha256
tar -xzf LogLayer-*-centos7-x86_64-offline.tar.gz
cd LogLayer-*-centos7-x86_64
./start.sh --no-browser
# 浏览器打开 http://127.0.0.1:12345

# 允许内网其他机器访问（仅在可信网络使用）：
./start.sh --no-browser --host 0.0.0.0
```

包内包含独立 Python 3.12（glibc 2.17）、全部 Python 依赖、静态 musl rg；无需系统 Python、pip 或网络。请解压到运行用户可写的目录，或以该用户身份解压。

## 2. 构建与发布

```bash
python tools/build_release.py
```

脚本会：

1. `npm run build` 构建前端；
2. 把前端、当前平台的 `ripgrep` 与许可证复制到 `backend/loglayer/assets/`；
3. 生成平台 wheel：Linux 为 `loglayer-<version>-py3-none-manylinux_2_17_x86_64.whl`，Windows 为 `loglayer-<version>-py3-none-win_amd64.whl`；
4. 在临时虚拟环境中安装 wheel，启动服务并检查 `/api/version`、首页和真实浏览器加载。

发布流程由 tag 触发（`.github/workflows/release.yml`）：

- 推送 `v*` tag → 在 Ubuntu/Windows 矩阵构建平台 wheel → 发布 PyPI（Trusted Publishing）；
- 同一提交构建并推送 `ghcr.io/<owner>/loglayer` 镜像；
- 创建 GitHub Release 并附带 Windows/Linux wheel。

PyPI 首次发布前需要在 PyPI 项目设置中配置 Trusted Publisher（GitHub Actions、environment `pypi`）。

## 3. 网络与安全

默认只监听 `127.0.0.1:12345`，回环地址无认证以便本地零配置使用。

- **令牌认证**：`--token <token>` 或 `LOGLAYER_TOKEN`。启用后 `/api/*`（除 `/api/version`）要求 `Authorization: Bearer <token>`，`/ws` 要求 `?token=<token>`；WebSocket 握手鉴权失败以 1008 关闭。
- **非回环自动令牌**：`--host 0.0.0.0` 等非回环地址未显式配置令牌时，启动会自动生成随机令牌并打印带 `?token=` 的访问 URL；仍建议在不可信网络前加反向代理/防火墙。
- **只读模式**：`--read-only` 或 `LOGLAYER_READ_ONLY=1`。拒绝导出到文件、工作区状态/文件历史/旧配置写入、书签写入、缓存配置/清理等显式写入 API（403）；计算/查看接口不受影响。
- **允许根目录**：`--allowed-root DIR`（可重复）或 `LOGLAYER_ALLOWED_ROOTS`。所有文件系统路径 API（打开文件、列目录、工作区搜索、导出路径、工作区存储路径等）仅允许解析后真实路径位于根目录内，越界与符号链接逃逸返回 403。

前端从 URL `?token=` 读取令牌一次，存入当前标签页 sessionStorage 并立即从地址栏移除；所有 REST/WebSocket 请求自动附带凭据。

## 4. 插件

- 已安装环境：通过 `loglayer.plugins` entry point 注册插件；
- 源码运行：`examples/plugins/` 下的 manifest 插件会被加载；
- 插件需要 `loglayer.plugin.json` manifest，并遵循 `docs/LAYER_DEV_GUIDE.md` 的契约。

## 5. 常见问题

- **搜索/过滤失效**：确认包内 `loglayer/assets/bin/<platform>/rg` 存在，或系统 `PATH` 中有 `rg`。
- **浏览器没有自动打开**：手动访问命令输出的地址；服务器环境请使用 `--no-browser` 后自行访问。
- **端口冲突**：LogLayer 会优先复用已运行的实例，否则自动选择空闲端口。
- **非 UTF-8 日志**：当前读取与搜索链路按 UTF-8 解码，可能出现替换字符。
