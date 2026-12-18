# Design

## Context

gzip 打开路径为保证 mmap 可读，需要在编码解析前物化解压缓存；若不预先校验显式编码，非法编码的确定性输入错误会留下 `.loglayer/decompressed` 文件。

## Decisions

- 在 `open_file` 的 `isfile` 检查后、gzip 分支前校验 `encoding not in (None, "", "auto")` 时调用 `get_encoding_info(encoding)`；抛 `ValueError` 直接打印 `[Bridge] Invalid encoding: ...` 并返回 False。
- 预校验只做编码名合法性（O(1) 注册表查找），不读文件、不写磁盘；`resolve_encoding(encoding, sample)` 仍在打开映射后解析实际编码，保持自动检测与合法显式编码语义不变。
- 非法编码失败发生在路径有效性检查之后，保持原有错误优先级：不存在/目录仍返回失败但不触发编码提示。

## Risks

- 低风险：仅改变非法显式编码的失败时机提前；合法 gzip/普通文件行为由既有测试 + 新增测试覆盖。
