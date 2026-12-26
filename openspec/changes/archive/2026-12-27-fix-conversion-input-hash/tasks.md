# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `conversion_detects_in_place_source_change_during_streaming`；初始失败：转换返回 Ok 成功发布被改写内容。

## 2. 实现

- [x] 2.1 流式转换读取截止前缀时同步累计输入 SHA-256，并在 `scanner.finish`/发布前与 `snapshot.sha256` 比对，不一致返回 `SourceChanged`。

## 3. 验证

- [x] 3.1 新测试与既有 conversion 测试（append cutoff、cancel cleanup 等）全部通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
