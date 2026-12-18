# Tasks

## 1. 验收测试（先红）

- [x] 1.1 打开损坏 gzip 返回 False 且不切换工作区/不创建 .loglayer（修复前失败 → 红）。
- [x] 1.2 合法 gzip 仍正常打开并切换工作区/加载行数。

## 2. 实现

- [x] 2.1 gzip 解压不提前切换工作区；materialize_gzip 损坏错误不回退并清理新建空目录。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-gzip-open-side-effects --strict` 通过并归档。
