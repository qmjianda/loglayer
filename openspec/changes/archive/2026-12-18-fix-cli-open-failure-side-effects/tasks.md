# Tasks

## 1. 验收测试（先红）

- [x] 1.1 CLI 打开损坏 gzip 失败不切换工作区、不创建 `.loglayer`（修复前红）。
- [x] 1.2 CLI 打开合法文件成功后以文件目录初始化工作区。
- [x] 1.3 已有工作区时 CLI 打开其他目录文件不切换工作区。

## 2. 实现

- [x] 2.1 移除 `apply_cli_paths` 文件分支的预置 `set_workspace_dir`，委托 `open_file`。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-cli-open-failure-side-effects --strict` 通过并归档。
