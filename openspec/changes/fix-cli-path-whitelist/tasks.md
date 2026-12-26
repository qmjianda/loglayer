# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::cli_paths_outside_allowed_roots_are_skipped_by_ready`；初始失败：越界文件 `secret.log` 返回 `ok: true` 并被打开，越界目录切换了工作区。

## 2. 实现

- [x] 2.1 `Ready` 遍历 pending 路径前校验 `state.path_allowed`，越界打印错误并返回 `ok=false`，不打开/不切工作区。
- [x] 2.2 `main.rs` 提前解析 `AccessPolicy` 并过滤 CLI 位置参数，越界打印 `[CLI] Path outside allowed roots` 后跳过。

## 3. 验证

- [x] 3.1 新宿主测试（白名单内正常、越界文件/目录跳过、工作区保持 A）转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
