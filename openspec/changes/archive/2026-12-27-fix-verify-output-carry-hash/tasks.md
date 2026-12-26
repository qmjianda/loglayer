# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `text_validation::tests::conversion_succeeds_when_multibyte_output_crosses_verify_chunk_boundary`；初始失败：`convert_log_file_snapshot` 返回 `OutputInvalid("converted output hash mismatch")`（合法 UTF-8 `中` 与真实非法日志替换 U+FFFD/U+2400 跨 64KiB 边界）。

## 2. 实现

- [x] 2.1 重写 `verify_derived_output`：`pending` 仅保留 BOM 判定字节/未完成 UTF-8 尾字节；只对完整前缀做 NUL 检查与哈希；EOF 尾字节不完整则报错。
- [x] 2.2 测试覆盖合法中文跨边界与非法日志 `\x81\x00` → U+FFFD/U+2400 跨边界输出校验。

## 3. 验证

- [x] 3.1 新回归测试与既有转换/流式输出测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
