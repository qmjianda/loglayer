# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `FileTree.test.tsx` 新增刷新竞态用例：先请求挂起 → 点击刷新并解析新目录 → 再解析旧目录，断言旧内容不覆盖新内容（修复前失败：stale.log 出现）。

## 2. 实现

- [x] 2.1 `TreeNode` 增加请求序号并在路径变化/卸载时失效旧请求，响应/错误仅最新请求落地。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-file-tree-stale-refresh --strict` 通过并归档。
