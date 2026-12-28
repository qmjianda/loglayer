# Tasks

## 1. 规范与先红

- [x] 1.1 新增 `pip-distribution` delta spec，覆盖平台 wheel、启动器透传、版本同步与发布。
- [x] 1.2 先写 `python/tests/test_cli.py` 与 `tools/build_pip_wheel.py` 契约测试，初始失败（红）。

## 2. 实现

- [x] 2.1 新增 `python/loglayer` 启动器（平台目标映射、内置二进制定位、`LOGLAYER_BIN` 覆盖、POSIX exec/Windows 退出码透传）。
- [x] 2.2 新增根 `pyproject.toml`（动态版本、零依赖、console script）。
- [x] 2.3 新增 `tools/build_pip_wheel.py` 组装平台 wheel（含可执行位）并校验产物元数据。
- [x] 2.4 `tools/release.py` 纳入 `python/loglayer/__init__.py` 版本来源。
- [x] 2.5 更新 `release.yml`（musl 静态 Linux 构建、wheel 构建/安装冒烟、PyPI trusted publishing、SHA256SUMS、workflow_dispatch 回填）。
- [x] 2.6 更新 `ci.yml`、`scripts/verify.sh`、README/DEPLOY/AGENTS 文档。

## 3. 验证与发布

- [x] 3.1 Python 单测、wheel 构建、twine check、venv 安装冒烟、`cargo test --workspace`、`verify.sh`、`build-release.sh`、`openspec-cn validate --strict` 通过。
- [ ] 3.2 推送分支、CI + light E2E 全绿后合并 PR。
- [ ] 3.3 归档 OpenSpec 变更。
- [ ] 3.4 为 0.5.1 上传 SHA256SUMS、构建并发布 PyPI 平台 wheel，验证 `pip install loglayer==0.5.1` 可启动 0.5.1。
