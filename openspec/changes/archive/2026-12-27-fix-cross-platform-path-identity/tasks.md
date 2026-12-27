# Tasks

## 1. 复现（红）

- [x] 1.1 `useFileManagement.test.tsx` 新增 Unix 大小写/反斜杠去重用例（旧代码 2 条失败）。
- [x] 1.2 `FileTree.test.tsx` 新增仅大小写不同文件的激活/已打开标记用例（旧代码两行同时激活）。
- [x] 1.3 `useWorkspaceConfig.restore.test.ts` 新增 Unix 相对路径字面反斜杠还原用例（旧代码改写为 `/`）。
- [x] 1.4 Rust `state::persistence_tests::stored_paths_preserve_platform_separator_semantics`（旧代码 `logs/a/b.log`）。

## 2. 实现

- [x] 2.1 新增 `frontend/src/utils/pathIdentity.ts` 共享平台感知路径 helper。
- [x] 2.2 `useFileManagement`/`FileTree`/`App` 改用共享路径身份比较。
- [x] 2.3 `useWorkspaceConfig` 使用共享相对路径还原；Rust `to_stored_path` 仅 Windows 归一反斜杠。

## 3. 验证与看护

- [x] 3.1 目标组件/Hook/工具测试先红后绿；新增 `pathIdentity.test.ts` 覆盖 Linux/Windows 两种语义。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [x] 3.3 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.4 全仓同类路径比较入口扫描并记录结论（见 design.md）。
- [x] 3.5 `openspec-cn validate --strict` 通过并归档主规范。
- [x] 3.6 推送分支、CI + light E2E 全绿后合并 PR。
