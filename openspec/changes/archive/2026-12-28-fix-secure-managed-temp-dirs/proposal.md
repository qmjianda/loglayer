# Proposal

## Why

受管缓存/回退目录在创建时直接 `create_dir_all` 并随后写入或清理文件，未统一校验路径不是符号链接、属于真实目录且权限私有：

- `text_validation::fallback_conversion_dir` 使用可预测的 `/tmp/loglayer-<uid>/converted`，`resolve_conversion_output_dir` 直接 `create_dir_all` 并忽略 `set_permissions` 错误；预置同名符号链接/宽权限目录可把转换产物重定向到目标目录或导致启动清理误删文件。`USER`/`UID` 环境值也未经净化直接拼入路径。
- `compressed::materialize_gzip` 回退目录固定为共享的 `/tmp/loglayer-decompressed`，先 `prepare_in_dir` 再根据 I/O 错误回退；工作区 `.loglayer` 或回退目录为符号链接时仍照样跟随写入，跨用户共享目录还会导致后启动用户不可写。
- 工作区持久化 `state.rs::write_atomic`/`load_doc` 直接读写 `<workspace>/.loglayer/workspace*.json`，`.loglayer` 为符号链接时可读写工作区外部文件。
- `resolve_managed_dir` 在发现 `.loglayer/converted` 符号链接逃逸前已 `create_dir_all` 在外部创建目录，产生越界副作用。

## What Changes

- 核心新增共享 `managed_dir` 模块：逐级校验/创建受管目录，拒绝符号链接/普通文件占位，Unix 上收紧为 `0700` 并拒绝组/其他用户权限，通过探测文件验证真实可写；用户标识净化为单级安全目录片段。
- `compressed::materialize_gzip`：工作区 `.loglayer/decompressed` 经共享防线创建/校验；不可用或符号链接逃逸时回退 `<temp>/loglayer-<scope>/decompressed` 安全临时目录，不跟随写入外部。
- `text_validation`：工作区 `.loglayer/converted` 与回退 `<temp>/loglayer-<scope>/converted` 均接入共享防线；回退目录按用户隔离且校验失败直接报错；启动清理仅处理通过校验的私有目录。
- `state.rs` 工作区持久化：读取前校验 `.loglayer` 为真实目录（不跟随符号链接），写入前经共享防线创建/校验并收紧权限；失败返回 false 并保持既有内存回滚。
- 新增先红后绿回归测试：符号链接回退目录拒绝、工作区 `.loglayer` 符号链接不写外部并安全回退、工作区持久化不读不写外部；共享防线覆盖非目录占位、路径穿越片段、私有权限创建/旧目录收紧与符号链接拒绝。

## Capabilities

### Modified Capabilities

- `local-access-security`：新增「受管目录与回退临时目录安全创建」Requirement。
- `compressed-log-reading`：新增「gzip 解压受管目录不得跟随符号链接逃逸」Requirement。
- `invalid-log-file-conversion`：新增「转换回退目录安全隔离与校验」Requirement。
- `workspace-persistence`：新增「工作区持久化目录不得越界读写」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/managed_dir.rs`（新增）、`compressed.rs`、`text_validation.rs`、`lib.rs`
- 宿主：`crates/loglayer-local/src/state.rs`
- 文档：`docs/INVALID_LOG_FILE_CONVERSION.md`
- 协议/前端/版本号/依赖无变化
