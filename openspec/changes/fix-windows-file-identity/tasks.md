# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `watch::tests::read_meta_reports_platform_file_identity` 与 `text_validation::tests::file_identity_is_available_on_supported_platforms`（Windows 修复前 dev/ino 为 0 失败；Linux 已具备身份）。

## 2. 实现

- [x] 2.1 `watch::read_meta` 增加 Windows `volume_serial_number`/`file_index` 分支。
- [x] 2.2 `Session::open` 初始化 `file_dev/file_ino` 使用同一 Windows 身份。
- [x] 2.3 `text_validation::file_identity` 增加 Windows 分支。

## 3. 验证

- [x] 3.1 Linux `cargo test --workspace` 通过（本地新测试通过；Windows 分支由 CI windows-latest 编译与测试验证）。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过（含 Windows CI）。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
