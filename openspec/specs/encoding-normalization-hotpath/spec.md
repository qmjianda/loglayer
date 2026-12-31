# encoding-normalization-hotpath Specification

## Purpose
TBD - created by archiving change optimize-encoding-normalization-hotpath. Update Purpose after archive.
## Requirements
### Requirement: `normalize_encoding` 对所有既有 canonical id 与别名保持完全等价

`normalize_encoding(name: &str) -> Option<&'static str>` MUST 对全部既有支持编码的 canonical id、全部旧别名（大小写不敏感、去除首尾 Unicode 空白并删除 `_`/`-`/ASCII 空格后匹配）返回与旧实现完全相同的 canonical id；MUST NOT 新增/删除别名或改变别名到 canonical id 的映射（如 `utf16`/`utf16le` → `utf-16-le` 而非 BE、`gb2312`/`cp936`/`xgbk` → `gbk`、`gb18030` 独立、`windows-1252` 吸收 `latin1`/`iso88591`）。未知/空/仅空白输入 MUST 返回 `None`；`to_lowercase()` 的 Unicode 展开与 `trim()` 的 Unicode 空白语义（含 U+00A0 等）MUST 保持与旧实现一致；不得改变 `resolve_encoding` 对非法编码返回 `Err("Unsupported encoding: ...")` 的行为。

#### Scenario: 全部 canonical id 与别名（含大小写/分隔符/空白）逐项等价

- **WHEN** 对 `SUPPORTED_ENCODINGS` 中每个 canonical id 及其旧别名表执行 `normalize_encoding`，输入覆盖原样、全大写/混合大小写、下划线/连字符/空格分隔（如 `UTF-8`、`utf_8`、`UTF-16 LE`、`UTF16-LE`、`GB_2312`、`Shift-JIS`、`windows-31j`、`ISO_8859_1`、`ksc5601-1987`）、首尾全部 ASCII 空白（`\t\n\x0b\x0c\r `，如 `"\tutf-8\n"`、`"\x0bUTF-8\x0c"`、`"\r utf_8 \t"`）以及 Unicode 空白（trim 后为纯 ASCII 的 `"\u{a0}utf-8"`、`"utf-8\u{a0}"`、`"\u{3000}UTF_8 "`；内部保留非 ASCII 空白的 `"utf\u{a0}8"`）
- **THEN** 返回值与旧实现逐项完全相同（`utf-8` / `utf-16-le` / `utf-16-be` / `gbk` / `gb18030` / `big5` / `shift_jis` / `euc-jp` / `euc-kr` / `windows-1252` / `windows-1251` 各自 key 集合不变；`"u"+" ".repeat(1000)+"t_f-8"`、`"u t f - 8"`、`"utf--8"` 等分隔符包裹合法别名仍返回 `Some("utf-8")`）
- **AND** 实现内部静态表为 36 个唯一规范化键、与旧 `match` 分支顺序/返回值一致，全部值均在 `SUPPORTED_ENCODINGS` 中且无重复/前缀冲突匹配；所有 ASCII 输入走先 `trim()` 后 `is_ascii()` 的零分配快路径，非 ASCII 输入（`"üTf-8"`、`"İ"`、`"UTF-8\u{0301}"`）回退旧 `alias_key` 保持 Unicode `to_lowercase` 语义

#### Scenario: 未知、空、None 与空白/分隔符/超长边界行为不变

- **WHEN** 调用 `normalize_encoding` 传入 `""`、`" "`、`"  \t\n"`、`"\t\n\x0b\x0c\r "`、`None`（通过 `resolve_encoding(None/Some("")/Some("auto"))`）、`"utf-7"`、`"utf-32"`、`"unknown"`、`"x".repeat(1000)`、`"x".repeat(10_000)`、`"utf8".repeat(1000)`，以及含内部未删除字符的输入（如 `"utf\t8"`、`"utf 8"`、`"utf--8"`、`"u"+"_".repeat(1000)+"tf-8"`）
- **THEN** 旧实现返回 `None` 的输入全部仍返回 `None`（`"utf\t8"` 因内部 tab 不删除而为 `None`；1000/10000 字符未知串因保留字节超过栈缓冲上限返回 `None`，不 panic、不截断后误命中）；`"utf 8"`/`"utf--8"`/大量分隔符包裹合法别名等删除 `_`/`-`/空格后可匹配的输入返回 `Some("utf-8")`（跳过的分隔符不占缓冲、不触发提前返回）
- **AND** `resolve_encoding(Some("bad"))` 仍返回 `Err("Unsupported encoding: \"bad\"")`；`resolve_encoding(None/Some("")/Some("auto"))` 仍走编码检测语义，`trim_line_cr`/`decode_cow` 对未知/空编码字符串仍回退 `"utf-8"` 行为不 panic

#### Scenario: `spec`/`encoding_rs_for`/`bom_length`/检测结果不漂移

- **WHEN** 以 canonical id 与别名调用 `spec`、`encoding_rs_for`、`bom_length`，并对 UTF-8/UTF-16 LE/BE BOM、GBK/GB18030/Big5/Shift_JIS/EUC-JP/EUC-KR 采样执行 `detect_encoding`
- **THEN** 返回的 `EncodingSpec`（id/label/line_break/bom）、`&'static Encoding` 实例、BOM 长度与检测结果与旧实现完全一致
- **AND** 不改变 `SUPPORTED_ENCODINGS` 的顺序、字段与内容

### Requirement: `trim_line_cr` 在全部编码与边界输入上逐字节等价

`trim_line_cr(bytes, encoding)` MUST 对单字节换行编码（`utf-8`/`gbk`/`gb18030`/`big5`/`shift_jis`/`euc-jp`/`euc-kr`/`windows-1252`/`windows-1251`）仅在末尾字节为 `\r` 时去掉 1 字节；对 `utf-16-le` 仅在末尾为完整 CR 码元 `\r\0` 时去掉 2 字节；对 `utf-16-be` 仅在末尾为完整 CR 码元 `\0\r` 时去掉 2 字节；其余情况 MUST 原样返回同一借用切片，不得越界/panic/分配或改变切片内容。编码名以任意旧别名（含大小写/空白）传入时 MUST 与 canonical id 结果相同。

#### Scenario: 单字节编码与空/超长输入

- **WHEN** 以 `utf-8`、`gbk`、`windows-1252` 等单字节换行编码（含别名如 `UTF8`、`GBK`、`latin1`、未知编码回退）对 `b""`、`b"line"`、`b"line\r"`、`b"\r"`、`b"line\r\r"`、多字节非 ASCII 内容、含内部 `\r` 但不以 `\r` 结尾的输入、以及超长行（≥1MiB）调用 `trim_line_cr`
- **THEN** 仅末尾为 `\r` 的输入去掉最后 1 字节，其余输入返回与输入相同的切片（逐字节一致），空输入与超长行不 panic
- **AND** 返回切片为输入的子切片借用（无堆分配、无内容复制）

#### Scenario: UTF-16 LE/BE 尾部 CR 码元、奇数长度与非 CR 结尾

- **WHEN** 以 `utf-16-le` 调用并传入 `b""`、`b"A\0\r\0"`、`b"\r\0"`、`b"\r\0A\0"`、`b"A\0\r"`（奇数长度）、`b"A\0\r\0\r\0"`、`b"A\0x"`；以 `utf-16-be` 调用并传入 `b""`、`b"\0A\0\r"`、`b"\0\r"`、`b"\0\r\0A"`、`b"\0A\r"`（奇数长度）、`b"\0\r\0\r"`、`b"\0x"`，并分别用别名（`UTF-16 LE`、`utf16`、`UTF_16_BE`）重复测试
- **THEN** LE 仅当以 `\r\0` 结尾时返回去掉最后 2 字节的切片（`b"A\0\r\0"` → `b"A\0"`，`b"\r\0"` → `b""`，`b"A\0\r\0\r\0"` → `b"A\0\r\0"`）；BE 仅当以 `\0\r` 结尾时去掉最后 2 字节（`b"\0A\0\r"` → `b"\0A"`，`b"\0\r"` → `b""`，`b"\0\r\0\r"` → `b"\0\r"`）
- **AND** 奇数长度（LE `b"A\0\r"`、BE `b"\0A\r"`）、非 CR 结尾、CR 在行首/中间（`b"\r\0A\0"`、`b"\0\r\0A"`）与空输入均原样返回，不发生切片越界或误删普通字节；别名与 canonical id 结果完全一致

### Requirement: `decode_cow`/`decode_bytes`/`line_content_bytes` 在全部编码与边界输入上逐字节等价

`decode_cow` MUST 对全部 11 种支持编码及其别名返回与旧实现逐字节相同的文本；UTF-8 有效字节 MUST 仍返回 `Cow::Borrowed`（零拷贝），非法 UTF-8 按 `from_utf8_lossy` 替换 U+FFFD；非 UTF-8 编码 MUST 使用同一 `encoding_rs` 编码实例的 `decode_without_bom_handling` 语义（不剥离 BOM、不做 BOM sniffing/编码检测、奇数尾部 UTF-16 字节/未配对代理项/非法序列替换行为不变）。`decode_bytes` MUST 等于 `decode_cow(...).into_owned()`；`SourceFile::line_content_bytes` MUST 仍先裁剪行尾 CR 且返回借用子切片；`SourceFile::decode_line`/`decode_cow`/`ScanSource::decode_line` MUST 保持“先 trim_line_cr 后解码”的顺序与结果。

#### Scenario: 11 种编码 × 边界字节逐字节对拍（free functions + `SourceFile` 全部逐行方法）

- **WHEN** 对 `utf-8`、`utf-16-le`、`utf-16-be`、`gbk`、`gb18030`、`big5`、`shift_jis`、`euc-jp`、`euc-kr`、`windows-1252`、`windows-1251`（含各别名字符串传入）分别以固定字节 fixture 调用 `decode_cow`、`decode_bytes`、`line_content_bytes`、`trim_line_cr`、`SourceFile::line_content_bytes`、`SourceFile::decode_cow`、`SourceFile::decode_line`（通过 `SourceFile::from_memory(..., Some(alias))` 构造全部 11 种编码源）：覆盖空字节、纯 ASCII、含合法多字节字符、行首 BOM 字节（U+FEFF 必须保留）、非法字节序列（U+FFFD 替换）、UTF-16 奇数长度尾部字节、未配对代理项、含 CRLF 行尾与内部 CR、末尾无换行、超长行
- **THEN** 全部输出与旧实现参考结果逐字节一致（`decode_bytes` 与 `decode_cow` 文本相同；`line_content_bytes` 返回裁剪 CR 后的同一子切片；`SourceFile::line_content_bytes` 返回按该源编码裁剪 CR 后的子切片；`SourceFile::decode_cow`/`decode_line` 等于先按编码正确 trim 再解码的旧结果，7 个 API 在全部 11 编码 × 全部边界 fixture 上逐字节对拍）
- **AND** UTF-8 有效输入 `decode_cow` 与 `SourceFile::decode_cow` 返回 `Cow::Borrowed`，非法 UTF-8 返回 `Cow::Owned`；非 UTF-8 返回与 `encoding_rs::Encoding::decode_without_bom_handling` 完全一致；`encoding_rs_for(normalize_encoding(..))` 与原实现指向同一 `&'static Encoding`（`std::ptr::eq`/name 对拍）；BOM 不被逐行解码剥离；`spec`/`bom_length`/`resolve_encoding`/`detect_encoding` 检测结果不漂移

#### Scenario: 小 fixture 与既有统计/搜索/过滤/渲染/工作区搜索语义不变

- **WHEN** 对 UTF-8/GBK/UTF-16 LE/BE 的含 CRLF/LF 小 fixture 与既有 `large_test.log` 运行 stats、日志级别统计、搜索、时间过滤（含相对时间）、图层过滤/TRANSFORM、渲染与工作区搜索相关既有测试
- **THEN** 全部既有测试保持绿色，可见行/匹配位图/统计计数/行文本与基线一致
- **AND** `SourceFile::encoding`、`encoding_label`、`encoding_source` 的 canonical 值与 `encodings` 协议字段不发生变化

### Requirement: 热路径消除每行编码归一化分配且性能达标

`normalize_encoding` 对全部 ASCII canonical id 与 ASCII 别名（含大小写/分隔符/首尾空白变体）MUST 走无堆分配快路径；`trim_line_cr` 与 `decode_cow` MUST 复用无分配归一化，不得在每次调用中构造临时 `String` 或线性遍历 `SUPPORTED_ENCODINGS`；非 ASCII 输入 MAY 回退旧 `alias_key` 路径以保持语义。实现不得新增全局/线程局部缓存或随行数增长的存储。1.3GB `SourceFile::decode_cow` 全量遍历相对基线（2.46s）MUST 达到 ≥2× 加速（目标 ≤1.23s，直接基线 0.807s 作为参照）；小文件与 GBK/UTF-16 等非 UTF-8 编码 MUST 不回退。

#### Scenario: 无分配/无回退路径的确定性测试证明

- **WHEN** 在独立 integration test binary `crates/loglayer-core/tests/encoding_allocations.rs`（参考 `streaming_validation_memory.rs` 的 `#[global_allocator]` 计数 `GlobalAlloc`；该 binary 仅含一个 `#[test]` 函数顺序执行、不 spawn 线程、不依赖 timing/不污染 lib 并行单测）中，以 `std::hint::black_box` 循环分别调用 `normalize_encoding`、`trim_line_cr`、`decode_cow`：输入覆盖全部 11 个 canonical id、全部 ASCII 别名（大小写/分隔符/空白变体）、非 ASCII 回退输入（如 `"utf\u{a0}8"` 与 `"üTf-8"`）、ASCII 空白 trim 输入（`"\tUTF-8\n"`、`" utf_8 "`）、合法 UTF-8、非法 UTF-8、GBK 与 UTF-16 LE
- **THEN** canonical id 与全部 ASCII 别名的 `normalize_encoding`/`trim_line_cr`/`decode_cow`(合法 UTF-8) 调用期间分配计数增量为 0（每调用 0 allocs；UTF-8 有效 `Cow::Borrowed` 零拷贝）；GBK/UTF-16 LE 的 `decode_cow` 每调用恰好 1 次分配（仅解码结果 `String`）；非 ASCII 输入结果与旧实现一致
- **AND** 小 fixture 100k 行 `SourceFile::decode_cow` 的每行堆分配从基线 4 次降为 0 次；`trim_line_cr`/`decode_cow` 对 canonical id（尤其 `"utf-8"`）走直接 canonical 快路径不调用归一化；生产构建不启用任何计数探针/钩子，无热路径日志

#### Scenario: 1.3GB 基线 ≥2× 加速且小文件/非 UTF-8 不回退

- **WHEN** 使用临时基准程序在 `/tmp/opencode/large_test.log`（1.3GB / 22,919,353 行 / UTF-8，页缓存热）上多次测量 `SourceFile::decode_cow` 全量遍历，并在 100k 行 UTF-8 小 fixture 与 GBK/UTF-16 LE/BE 小 fixture 上分别测量优化前后耗时
- **THEN** 1.3GB 遍历中位耗时 ≤ 基线的 1/2（基线 2461.0ms → 目标 ≤1230ms，参照直接基线 807.3ms）；小 fixture 100k 行不回退（不超过基线 +10% 或 ≤5ms 噪声，预期下降）；GBK/UTF-16 小 fixture 不回退（逐行分配从 5 次降为 1 次，预期下降）
- **AND** 不写脆弱绝对耗时单测；基准命令、环境与原始数字记录到 `docs/BENCHMARKS.md`，临时程序/脚本在 Phase 3 结束后清理

#### Scenario: 既有回归测试全绿

- **WHEN** 运行 `cargo check --workspace`、`cargo test --workspace`、`cargo test -p loglayer-core --lib encoding::tests` 以及 stats/搜索/时间过滤/渲染/工作区搜索相关测试
- **THEN** 全部测试通过（0 failed），`encoding.rs` 与 `source.rs` 新增等价/边界/计数测试为绿，既有测试预期未被修改

### Requirement: 公开 API、协议、前端、依赖与字段不变

本次优化 MUST NOT 改变任何公开函数签名/返回类型（`normalize_encoding`、`spec`、`encoding_rs_for`、`trim_line_cr`、`decode_bytes`、`decode_cow`、`bom_length`、`resolve_encoding`、`list_encoding_options`、`SourceFile`/`ScanSource` 公开方法）、`SourceFile`/`ScanSource` 公开字段与构造路径语义（默认不新增私有字段，若因基准必须新增则须同步全部构造路径且不影响 `encoding` 字符串/序列化/协议）、`loglayer-protocol` 生成类型、前端行为、依赖清单与版本号。

#### Scenario: API/协议/前端/依赖/范围只读校验

- **WHEN** 检查 `git diff --stat` 与差异内容、运行 `npm run protocol:check` 与 `cargo check --workspace`
- **THEN** 仅 `crates/loglayer-core/src/encoding.rs`（及必要时 `source.rs` 中 decode/trim 相关最小局部与测试）、`docs/BENCHMARKS.md` 与本次 OpenSpec 变更目录有差异；无 `Cargo.toml`/`Cargo.lock`/`package.json` 依赖变化、无 `frontend/` 或 `generated/`/协议变化、无版本号变更
- **AND** 不修改/回滚第 1–4 轮既有未提交改动（`source.rs`、`compressed.rs`、`parallel.rs`、`stats.rs`、`text_validation.rs`、`host.rs`、`state.rs`、`docs/BENCHMARKS.md` 既有内容、既有 OpenSpec 归档/spec），不触碰 `access.rs`/`rpc.rs`/其它既有 OpenSpec 变更，不创建 git commit、不 archive、不发布

