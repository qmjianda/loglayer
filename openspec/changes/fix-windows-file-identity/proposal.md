# Proposal

## Why

文件监视与非法日志转换的源身份校验依赖 `(dev, ino)`，但 `watch::read_meta`、`Session::open` 与 `text_validation::file_identity` 在非 Unix 平台全部返回 `(0, 0)`（包括 Windows）。后果：

- Windows 上监视无法区分同路径轮转/替换（dev/ino 恒等），大小不等的替换只能按大小归为 append/truncate 或依赖前缀指纹，同大小替换被归为 rewrite 而非 replace；`watch_detects_replacement_with_same_size_and_mtime` 类场景无法识别身份；
- 转换快照/过程中源文件被同内容大小相同的另一文件替换时，身份校验被跳过（仅靠内容哈希兜底）。

当前稳定 Rust 的 Windows `MetadataExt` 尚未稳定 `volume_serial_number()`/`file_index()`（`windows_by_handle` 仍为 unstable）；稳定的 `creation_time()` 在新建/替换文件时变化，且可与毫秒 mtime 区分，可作为 Windows 稳定文件身份属性。

测试：新增跨平台 `watch::tests::read_meta_reports_platform_file_identity` 与 `text_validation::tests::file_identity_is_available_on_supported_platforms`，在 Windows 修复前 dev/ino 为 0 会失败（linux 已具备身份）。

## What Changes

- `watch::read_meta` 增加 `#[cfg(windows)]` 分支：使用 `creation_time()` 作为 `dev` 身份（`ino` 为 0）；其他非 Unix/Windows 平台保留 `(0,0)`。
- `Session::open` 初始化 `file_dev/file_ino` 时使用同一 Windows `creation_time()` 身份，使 watcher 基准与后续 `read_meta` 一致。
- `text_validation::file_identity` 增加 Windows 分支（`creation_time()` 转为 i64），转换快照与完成校验同样获得文件身份。
- 新增跨平台身份可用性回归测试。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：Windows 上文件身份必须非零并用于同路径替换检测。
- `invalid-log-file-conversion`：Windows 上转换快照身份可用于检测源文件替换。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 本地宿主：`crates/loglayer-local/src/watch.rs`、`crates/loglayer-local/src/state.rs`
- 协议/前端无变化、不改版本号。
