# Tasks

## 1. 验收测试（先红）

- [x] 1.1 合法 gzip + 非法显式编码打开失败不切换工作区且不创建 `.loglayer`（修复前红）。

## 2. 实现

- [x] 2.1 `open_file` 在任何解压副作用前校验显式编码合法性。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-gzip-invalid-encoding-side-effects --strict` 通过并归档。
