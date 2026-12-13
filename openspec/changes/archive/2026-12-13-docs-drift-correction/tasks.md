# Tasks

## 1. 文档修正

- [x] 1.1 重写 `docs/INDEXING_OPTIMIZATION.md`：当前实现/基线/否决方案/复现。
- [x] 1.2 修正 `AGENTS.md` 端口与 e2e 复用表述。
- [x] 1.3 修正 `LogRow` 虚拟化来源注释。

## 2. 验证

- [x] 2.1 `grep` 无 `e2e 会复用` / `Target: Reduce 23s` / `multiprocessing (Recommended)`
- [x] 2.2 `openspec-cn validate docs-drift-correction --strict`
- [x] 2.3 `npm run lint` / `format:check`

## 3. 收尾

- [x] 3.1 归档变更
