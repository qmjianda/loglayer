## Context

### 热点代码与调用链（行号证据）

- `encoding.rs:30-32`：`alias_key(value: &str) -> String { value.trim().to_lowercase().replace(['_', '-', ' '], "") }`。每次调用构造两个堆 `String`（`to_lowercase` 与 `replace`）。
- `encoding.rs:34-55`：`normalize_encoding(name)` 调 `alias_key`，按 `match key.as_str()` 映射到 canonical id，再执行 `SUPPORTED_ENCODINGS.iter().any(|s| s.id == id)`。
- `encoding.rs:57-60`：`spec(encoding)` 调 `normalize_encoding` 后再线性查找 `SUPPORTED_ENCODINGS`（打开/重编码路径，非逐行热路径）。
- `encoding.rs:81-102`：`trim_line_cr(bytes, encoding)` 每行调用 `normalize_encoding`，再按 `id == "utf-16-le"` / `"utf-16-be"` / 单字节 `\r` 分支裁剪。
- `encoding.rs:107-118`：`decode_bytes` → `decode_cow`，每行调用 `normalize_encoding`；UTF-8 走 `String::from_utf8_lossy`，其他编码走 `encoding_rs_for(id).decode_without_bom_handling(data).0`。
- `source.rs:1176-1187`：`SourceFile::line_content_bytes` → `encoding::trim_line_cr`；`SourceFile::decode_cow` → `line_content_bytes` + `encoding::decode_cow`，因此一次 `source.decode_cow(line)` 触发 2 次 `normalize_encoding`（UTF-8 有效行每行 4 次堆分配、26 字节分配量）。`SourceFile::decode_line` 同样叠加 `line_content_bytes` + `decode_bytes`。
- `source.rs:553-577`：`ScanSource::decode_line` 同构调用 `encoding::trim_line_cr` + `encoding::decode_bytes`；workspace search 等使用。
- 其他调用点（已由审计确认）：`stats.rs`、`time_index.rs`、`layers.rs`（过滤/TRANSFORM/`count_log_levels`）、`search.rs`、`source.rs::latest_timestamp`、显示/渲染行解码等均经 `SourceFile::decode_cow`/`decode_line`/`trim_line_cr`/`decode_bytes` 进入上述热点。调用者普遍传入 `SourceFile.encoding`（已由 `resolve_encoding` 归一化为 canonical id，如 `"utf-8"`/`"gbk"`/`"utf-16-le"`），但代码仍对 `&str` 重新归一化。

### 基线测量（Phase 1，真实执行）

环境：WSL Linux，CPU Intel Core i5-13400（16 逻辑线程），内存 11GiB，`rustc 1.101.0` release 构建；`/tmp/opencode/large_test.log` 为 1,311,409,579 字节 / 22,919,353 行 / UTF-8（页缓存热）。临时测量程序位于 `/tmp/opencode/bench_encoding`（独立路径依赖 `crates/loglayer-core`，自定义计数 `GlobalAlloc`，未修改仓库代码；Phase 1 结束清理）。命令：`./target/release/bench_encoding /tmp/opencode/large_test.log 3`。

| 指标 | 原始数字 | 说明 |
|:-----|:--------|:-----|
| `SourceFile::decode_cow` 全量逐行（1.3GB） | 2491.3 / 2449.4 / 2461.0 ms（中位 2461.0ms） | 22,919,353 行，UTF-8；每行 2 次 `normalize_encoding` |
| 直接基线：`\n` 切分 + 去尾 `\r` + `from_utf8_lossy` | 807.8 / 807.3 / 798.4 ms（中位 807.3ms） | 等价语义参考，含末尾空段多 1 项；比例约 3.05× |
| `split + trim_line_cr` 单项（1.3GB） | 1235.6 ms | `trim_line_cr` 单独开销（含 `normalize_encoding` 分配） |
| `normalize_encoding("UTF-8")` x1,000,000 | 38.44 ms；allocs=2,000,000（2.00/call）；13.0 bytes/call | 分配计数直接证明每次 2 次堆分配 |
| `normalize_encoding("gbk")` x1,000,000 | 36.14 ms | 别名/短 id 均同量级 |
| `normalize_encoding("UTF-16 LE")` x1,000,000 | 45.27 ms | 含去空格/连字符 |
| `trim_line_cr("utf-8")` x1,000,000 | 39.77 ms；allocs=2,000,000（2.00/call）；13.0 bytes/call | 与 normalize 同成本 |
| `encoding::decode_cow` x100,000（UTF-8） | allocs=200,000（2.00/call，13.0 bytes/call） | 有效 UTF-8 的 `Cow` 为借用，分配全部来自 `normalize_encoding` |
| `encoding::decode_cow` x100,000（GBK） | allocs=300,000（3.00/call，40.0 bytes/call） | 2 次 normalize 分配 + 1 次解码结果 `String` |
| `encoding::decode_cow` x100,000（UTF-16 LE） | allocs=300,000（3.00/call，54.0 bytes/call） | 同上 |
| 小 fixture 100,000 行（每行 CRLF，UTF-8）`SourceFile::decode_cow` | 9.675 / 9.764 / 9.782 ms；allocs=400,000（4.00/行，26.0 bytes/行） | 4 次分配 = `trim_line_cr` 2 次 + `decode_cow` 2 次 |

### 正确性基线（既有行为，必须逐项保持）

`normalize_encoding` 当前 alias 映射（已由临时程序对 76 个输入实测确认；不区分大小写、去首尾 Unicode 空白并删除所有 `_`/`-`/ASCII 空格后匹配）：

- `utf-8`: `utf8` / `utf8sig` / `ascii` / `usascii`；含 `utf-8-sig`、`utf_8`、`" utf-8 "`、`UTF8`、`US_ASCII`、`utf-8\u{a0}`（`trim` 去 U+00A0）等
- `utf-16-le`: `utf16le` / `utf16`（`UTF_16`、`utf-16 le` 等）
- `utf-16-be`: `utf16be`
- `gbk`: `gbk` / `gb2312` / `gb231280` / `cp936` / `xgbk`
- `gb18030`: `gb18030`
- `big5`: `big5` / `big5hkscs` / `cp950` / `csbig5`
- `shift_jis`: `shiftjis` / `sjis` / `cp932` / `windows31j` / `ms932` / `xsjis`
- `euc-jp`: `eucjp` / `xeucjp`
- `euc-kr`: `euckr` / `cp949` / `windows949` / `ksc5601` / `ksc56011987`
- `windows-1252`: `windows1252` / `cp1252` / `latin1` / `iso88591`
- `windows-1251`: `windows1251` / `cp1251`
- 空串、仅空白（如 `" "`）、`utf-7`、`utf-32`、`unknown` 以及未在表内的任意字符串 → `None`（`resolve_encoding(Some(...))` 返回 `Err("Unsupported encoding: ...")`；`trim_line_cr`/`decode_cow` 回退 `"utf-8"`）。
- `trim_line_cr`：对 `"utf-16-le"` 仅当 `bytes.ends_with(b"\r\0")` 才切去末尾 2 字节（`b"A\0\r\0"` → `b"A\0"`；`b"A\0\r"` 奇数长度不变，`b"\r\0"` → `b""`）；`"utf-16-be"` 仅当 `bytes.ends_with(b"\0\r")` 才切去末尾 2 字节；其余编码（utf-8/gbk/单字节换行等）仅当 `bytes.last() == Some(&b'\r')` 时切去 1 字节；空切片不变。
- `decode_cow`/`decode_bytes`：不剥离 BOM（行首 U+FEFF 保留）；UTF-8 有效字节返回借用 `Cow::Borrowed`（非法序列按 `from_utf8_lossy` 替换 U+FFFD）；其他编码使用 `encoding_rs` 对应编码 `decode_without_bom_handling`，不做编码检测、不去行尾 CR、不改变替换字符行为。
- 既有 `encoding::tests` 6 项测试当前全绿（`cargo test -p loglayer-core --lib encoding::tests`）。

## Goals / Non-Goals

**Goals:**

- 消除逐行 `normalize_encoding` / `trim_line_cr` / `decode_cow` 的每行堆分配与别名表线性扫描；ASCII canonical id/别名走零分配快路径，非 ASCII 保持旧语义回退。
- `SourceFile::decode_cow` 1.3GB 全量遍历耗时相对 Phase 1 基线 2.46s 至少下降 2×（目标 ≤ 1.23s，接近直接基线 ~0.81s）；小 fixture 与非 UTF-8 编码不显著回退（预期非 UTF-8 仅保留必要的解码结果分配）。
- 全部既有结果（normalize 返回值、trim 字节切片、decode 文本、公开 API 返回类型）在全部支持编码与边界输入上逐字节一致。
- 保持简洁：只改 `encoding.rs` 内部实现与必要的最小 `source.rs` 内联；不改公开 API、协议、前端、依赖、字段布局与既有测试预期。

**Non-Goals:**

- 不改编码检测（`detect_encoding` / `resolve_encoding` / `detect_utf16_without_bom` / `strict_sample_decode` / `adjust_gb18030`）、BOM 处理、`SUPPORTED_ENCODINGS` 内容与顺序。
- 不新增编码别名、不改变不支持编码的错误行为、不引入新依赖（不用 `smallvec`/`smol_str` 等）。
- 不重构 `SourceFile`/`ScanSource` 的索引、行切分、mmap、watch、导出/渲染路径；不缓存行内容/解码结果（内存红线）。
- 不承诺零分配的非 UTF-8 解码结果（`encoding_rs` 必须返回 `Cow<str>`/`String` 输出）；不优化 `spec()`/`bom_length()` 的打开路径成本（非逐行）。

## Decisions

### 1. 编码规范化：ASCII 零分配匹配 + 非 ASCII 回退旧逻辑（推荐）

保留 `pub fn normalize_encoding(name: &str) -> Option<&'static str>` 签名。**判定顺序是先在原始输入上执行 `name.trim()`，再判定 `trimmed.is_ascii()`**（不是 trim 之前）：

```rust
const MAX_ALIAS_KEY_BYTES: usize = 16; // 最长规范化别名 "windows1252"/"ksc56011987"/"windows1251" = 11 字节

pub fn normalize_encoding(name: &str) -> Option<&'static str> {
    let trimmed = name.trim(); // 与旧实现相同的 Rust str::trim()（Unicode 空白语义）
    if trimmed.is_ascii() {
        // 仅 ASCII：逐字节复刻旧 alias_key 的 ASCII 分支（ASCII 小写 + 删除 _ / - / 空格）
        let mut buf = [0u8; MAX_ALIAS_KEY_BYTES];
        let mut len = 0usize;
        for &b in trimmed.as_bytes() {
            let lower = match b {
                b'_' | b'-' | b' ' => continue, // 跳过的分隔符不占缓冲，也不截断
                b'A'..=b'Z' => b + (b'a' - b'A'),
                other => other,
            };
            if len == MAX_ALIAS_KEY_BYTES {
                // 保留字节数已达上限（>最长别名 11），后续再删分隔符也不可能命中任何别名
                return None;
            }
            buf[len] = lower;
            len += 1;
        }
        return lookup_alias_key(&buf[..len]); // 静态表返回 &'static str canonical id
    }
    // trim 后仍含任意非 ASCII 字符：回退旧 alias_key(name) + 旧 match（完整 Unicode to_lowercase/trim 语义）
    legacy_normalize_alias_key(name)
}
```

说明与精确边界：

- 判定在 `trim()` **之后**：`trim()` 是 Rust 标准库 `str::trim()`（去首尾 Unicode `White_Space`），与旧实现完全同一调用。ASCII 输入时它等价于仅去除首尾 `0x09 TAB (\t)`、`0x0A LF (\n)`、`0x0B VT (\x0b)`、`0x0C FF (\x0c)`、`0x0D CR (\r)`、`0x20 SPACE`（Unicode White_Space 的 ASCII 子集恰好是 U+0009..U+000D 与 U+0020，不含 0x1C..0x1F）。因为直接调用 `trim()` 而非自行实现，该语义按构造等价。
- 若 trim 后仍含任何非 ASCII 字符（如 `ü`、`İ`、内部 `\u{a0}`、`\u{3000}`），一律回退旧 `alias_key`，避免 `to_lowercase()` 多字符展开（`İ`→`i\u{307}`、`ẞ`→`ß`）或 Unicode 字符处理产生偏差；`trim` 已去掉首尾 Unicode 空白后结果恰为纯 ASCII 的输入（如 `"\u{a0}utf-8"`、`"utf-8\u{a0}"`）走快路径，与旧结果一致（旧逻辑也是先 trim 再 lowercase/replace）。
- 内部删除集合仅 `_`、`-`、ASCII 空格 `' '`（**不**删除内部 tab/换行/其他空白）。因此 `"utf\t8"` → `None`、`"utf 8"`/`"utf--8"`/`"utf__8"` → `Some("utf-8")`。
- 超长输入与栈缓冲：`MAX_ALIAS_KEY_BYTES = 16`（最长别名规范化后 11 字节）。**只有“保留字节”计入 `len`，被跳过的 `_`/`-`/空格不占缓冲也不触发提前返回 None**：`"u" + " ".repeat(1000) + "t_f-8"` 归一化为 `utf8` → `Some("utf-8")`；纯未知 1000/10000 字符在保留第 17 个字节时返回 `None`（不会截断后误命中，不会 panic）；非 ASCII 输入不进入该缓冲分支。
- 别名表：共 36 个唯一规范化键（覆盖 11 个 canonical id 经同一规范化后的键与全部旧别名；canonical id 的规范化键如 `utf-8`→`utf8`、`utf-16-le`→`utf16le`、`shift_jis`→`shiftjis` 已在别名键内）。静态表条目按旧 `match` 分支顺序排列，**所有键互斥**（旧 match 各 arm 键集合无重叠）；单测断言无重复键、每个值均在 `SUPPORTED_ENCODINGS` 中且唯一、全部 canonical id 与旧别名输入逐项返回旧结果，因此无顺序冲突（顺序保持旧 match 仅作防御性对齐）。
- 不把 canonical id 再查 `SUPPORTED_ENCODINGS`：静态别名表为单一映射表；`#[cfg(test)]` 全表断言与 `SUPPORTED_ENCODINGS` 覆盖/对应一致（每个 `SUPPORTED_ENCODINGS.id` 均能被 `normalize_encoding` 返回，且返回值必在支持集合内）。
- `spec`/`encoding_rs_for`/`resolve_encoding` 继续调用 `normalize_encoding`，行为不变（`spec` 仍线性找 `EncodingSpec`，非逐行）。

**测试向量（Q1 落实）**：

- ASCII 空白 trim：`"\tutf-8\n"`、`"\x0bUTF-8\x0c"`、`"\r utf_8 \t"`、`" \t\n\x0b\x0c\r "`（→ `None`）、`"utf\t8"`（内部 tab → `None`）
- 分隔符：`"UTF_8"`、`"utf-8-sig"`、`"utf--8"`、`"u t f - 8"`、`"u" + " ".repeat(1000) + "t_f-8"`（→ `Some("utf-8")`）
- Unicode 空白：`"\u{a0}utf-8"`、`"utf-8\u{a0}"`、`"\u{3000}UTF_8 "`（trim 后 ASCII → `Some`）；`"utf\u{a0}8"`（内部 NBSP 保留 → `None`）
- 非 ASCII 回退：`"üTf-8"`、`"İ"`、`"UTF-8\u{0301}"`（结果与旧 `alias_key` 一致）
- 超长：`"x".repeat(1000)`、`"x".repeat(10_000)`、`"utf8".repeat(1000)`（→ `None`，不 panic、不截断误命中）
- 空/未知：`""`、`" "`、`"utf-7"`、`"utf-32"`、`"unknown"`（→ `None`）
- 别名顺序：每个旧 match arm 的全部键与 canonical id 逐项对拍；断言 36 个唯一键、无重复、无额外命中。

### 2. `trim_line_cr` 与 `decode_cow` 的编码分派（canonical 直接快路径 + 统一实现）

- `trim_line_cr`：**先直接按 canonical id 匹配快路径**（尤其最常见 `"utf-8"` 不经过 `normalize_encoding`）：`match encoding` 对 11 个 canonical id（`"utf-8"`/`"gbk"`/`"gb18030"`/`"big5"`/`"shift_jis"`/`"euc-jp"`/`"euc-kr"`/`"windows-1252"`/`"windows-1251"` → 单字节去尾 `\r`；`"utf-16-le"` → 仅 `ends_with(b"\r\0")` 去 2 字节；`"utf-16-be"` → 仅 `ends_with(b"\0\r")` 去 2 字节）直接进入私有 `trim_by_kind(EncodingKind, bytes)`；`_` 分支再 `normalize_encoding(encoding).unwrap_or("utf-8")` 得到 `&'static str` 后走同一 `trim_by_kind`。`trim_by_kind` 是唯一 trim 语义实现（不复制逻辑）。
- `decode_cow`：同样先 `match encoding` 直接覆盖 canonical id：`"utf-8"` 最直接 `String::from_utf8_lossy(data)`（零调用、保持 `Cow::Borrowed`/`Cow::Owned` 语义）；其他 canonical id 经 `encoding_rs_for(id)`（静态字符串字面量）/`EncodingKind` 到同一个 `encoding_rs` 解码 helper；`_` 分支先 `normalize_encoding(...).unwrap_or("utf-8")` 再走同一 helper。返回值 `Cow<'a, str>` 与旧实现同型同借用语义；`decode_bytes` 仍为 `decode_cow(...).into_owned()`。
- `encoding_rs_for(id)` 的映射保持原样，私有 `EncodingKind`/`decode_by_id` 与 `encoding_rs_for` 由单测逐项断言指向同一 `&'static Encoding`（`std::ptr::eq` 或 name 对拍），避免两份映射漂移。
- 该 canonical 直接快路径与方案 B 同时实现（B 让所有别名/外部 `&str` 也无分配，canonical 快路径进一步省去每行两次归一化/分派）。若基准仍未达 ≥2× 目标，再触发下方 Q2 的 `SourceFile` 私有缓存门槛，而不是预先引入双源状态。

### 3. 替代方案对比

| 方案 | 做法 | 优点 | 缺点/风险 | 结论 |
|:-----|:-----|:-----|:-----------|:-----|
| A. canonical id 快速 match + 回退 `alias_key` | `decode_cow`/`trim_line_cr` 先 `if encoding == "utf-8"` / `match encoding` 覆盖 11 个 canonical id，命中则跳过 `normalize_encoding`；未命中才走 `alias_key` | 改动最小；`SourceFile.encoding` 总是 canonical，**逐行分配可降为 0**；别名调用仍少量分配 | 只能覆盖逐行 canonical 调用；调用方传别名（`UTF-8`/`utf_16`）仍分配；`normalize_encoding` 本身未优化，`stats`/`search` 若传别名仍慢；重复 11 个 id 分支易与别名表漂移 | 作为 B 的补充（B 自动覆盖 canonical），不单独采用 |
| B. 无分配 alias_key 比较/规范化（推荐） | ASCII 输入在栈缓冲中归一化并与静态别名表匹配；非 ASCII 回退旧 `String` 逻辑；`trim_line_cr`/`decode_cow` 复用同一 `normalize_encoding` | **所有**调用点（含别名、含外部传入 `&str`）零分配；单一事实源；保持所有旧语义；改动集中在 `encoding.rs`；无需改 `SourceFile` 字段/构造路径 | 需仔细复刻 `trim`/`replace`/`to_lowercase` 语义与别名表；静态表需与 `SUPPORTED_ENCODINGS` 对拍测试 | **采用**（Phase 2 实现） |
| C. `SourceFile`/`ScanSource` 缓存 `EncodingKind` 枚举分派 | 打开/重编码时解析一次，`SourceFile` 增加私有字段（`EncodingKind`：Utf8/Utf16Le/Utf16Be/SingleByte(&'static Encoding) 或 11 变体），`line_content_bytes`/`decode_cow` 直接按枚举分支，不再解析字符串 | 逐行消除所有编码字符串解析，热路径最直接；`trim_line_cr` 仅需 kind 分支 | 需改 `SourceFile` 字段与 **全部**构造路径（`open`/`open_validated`/`from_memory`/`open_incremental`/`cutoff_view`/`reindex_with_encoding`）及 `ScanSource`；字段虽私有但构造点众多、易遗漏导致与 `encoding` 字符串不一致；free function 调用者（`layers`/`search` 等直接传 `&self.encoding`）仍需 B；引入双源状态一致性风险 | 作为 B 后的可选第二阶段：仅当 B 实测仍未达 ≥2× 目标时再引入；默认不采用，优先保持 `SourceFile` 字段不变 |
| D. 编码字符串→kind 静态映射 | 维护 `&[(&str, EncodingKind)]` 或 `match id` 映射 canonical id → enum，`SourceFile` 存 `kind` 或每次匹配 | 逻辑集中，`match` 高效；与 B 结合时 B 的静态别名表已直接返回 canonical id，再加 kind 映射只是分支 | 若每次逐行仍先 `match` `&self.encoding` 则没有额外收益（与 B 的 `match id` 等价）；若存字段则等同方案 C 的构造路径成本 | 作为 B 的内部实现细节（`EncodingKind` 私有辅助）而非独立字段缓存 |
| E. 保持 String 归一化仅优化分配（复用缓冲/小字符串） | 继续构造 `String`，但用线程局部/栈缓冲避免堆分配，或手写 `to_lowercase` 到 `String` 后 `replace` | 语义最容易保持；改动集中 | 无新依赖下仍需自写 UTF-8/Unicode 小写与缓冲，复杂度不低于 B；线程局部状态有并发/初始化成本；仍做 O(n) 构造与查表 | 不采用；B 的“ASCII 快路径 + 非 ASCII 旧路径”更简单且完全无分配 |
| F. 只加 `encoding == "utf-8"` 特判 | 在两个函数开头判断 `"utf-8"` 直接分支，其他仍走旧 `alias_key` | 改动极小，1.3GB UTF-8 立即可达目标 | 别名/其他编码仍每行 2 次分配；`GBK`/`UTF-16` 等场景未改善；特判与归一化规则可能不一致（如未来新增别名） | 不采用（B 已天然包含该快路径且覆盖全部别名/编码） |

### 4. 正确性、内存与边界风险（对抗式复核）

- **别名优先级/重复 alias**：旧实现 `match key.as_str()` 的键互不重叠（如 `utf16` 只映射 `utf-16-le`，`utf16le` 同理；`gbk`/`gb2312`/`gb18030` 独立）。静态表保持与旧 match **完全相同的 36 个规范化键与返回值、同一分支顺序**；不允许“前缀匹配”或把 `utf-16` 误判为 BE。单测编译期/运行时断言表无重复键、所有值均在 `SUPPORTED_ENCODINGS`、全部 canonical id 与别名逐项与旧参考一致。
- **空白与删除集合**：`trim()` 去首尾 **Unicode** 空白；内部只删 `_`/`-`/` ` 三个字符，**不删 tab/换行/其他空白**。ASCII 快路径用 `trimmed.is_ascii()` 判定并**只**跳过 `b'_'`/`b'-'`/`b' '`；不得用 `split_whitespace` 或删除所有 `is_ascii_whitespace()`；必须保留内部 `\t` 导致 `None` 的旧行为（`"utf\t8"` → `None`）。`"utf-8\u{a0}"` 因先 `trim()` 去尾部 NBSP 成为纯 ASCII，快路径返回 `Some("utf-8")` 与旧一致；`"utf\u{a0}8"` trim 后仍非 ASCII，走旧回退返回 `None`。
- **大小写**：`to_lowercase()` 是 Unicode 全小写，可能长度变化（`İ`→`i\u{307}`、`ẞ` 等）；ASCII 快路径只对字节 `A-Z` 加 32，非 ASCII 必须回退旧 `alias_key`。判定在 `trim()` 之后：首尾非 ASCII 空白被 trim 掉后若为 ASCII 可走快路径（与旧逻辑先 trim 一致），trim 后仍含任何非 ASCII 字符必须回退。
- **空串/仅空白/未知编码**：`""`、`" "`、`"  \t\n"`、`"\t\n\x0b\x0c\r"` → trim 后空 key → `None`；未知 `utf-7`/`utf-32` → `None`；`resolve_encoding(Some("bad"))` 错误消息保持。超长 ASCII 键：缓冲只计保留字节（跳过的分隔符不占缓冲、不提前终止），保留字节达到 `MAX_ALIAS_KEY_BYTES=16` 后再来第 17 个保留字节才返回 `None`；于是 `"u"+" ".repeat(1000)+"t_f-8"` 仍正确匹配 `utf-8`，1000/10000 字符未知串返回 `None` 不 panic、不截断误命中。
- **UTF-16 行尾 CR 与奇数长度**：`trim_line_cr` 必须保持 `ends_with(b"\r\0")` / `ends_with(b"\0\r")` 精确判断，只在命中时切 2 字节；奇数长度/半码元（如 LE `b"A\0\r"`、BE `b"\0A\r"`）不得误删末尾字节、不得越界 panic；空切片与仅 CR 码元（`b"\r\0"` → 空、`b"\0\r"` → 空）正确；非 CR 结尾不变。**不要**改为按 `u16` 解码或 `chunks_exact(2)` 重写，避免语义变化。
- **UTF-16 换行/`decode_cow`**：UTF-16 LE/BE 行字节由 `LineIndex` 按 `\n\0`/`\0\n` 切分，`decode_cow` 交给 `encoding_rs`；奇数尾部字节、未配对代理项、非法序列必须与旧 `decode_without_bom_handling` 输出逐字节一致（含 U+FFFD 替换）。不自行实现 UTF-16 解码器；`encoding_rs_for(normalized)` 查表与旧实现 `std::ptr::eq`/name 对拍一致。
- **BOM**：`decode_cow`/`decode_bytes` 仍不剥离 BOM（行首合法 U+FEFF 保留），只有 `LineIndex` 在建索引/`bom_length` 在源起点跳过；优化不得引入 BOM 剥离或误用 `encoding_rs::Encoding::decode`（它会做 BOM sniffing）。
- **UTF-8 借用语义**：`decode_cow` 对有效 UTF-8 必须仍返回 `Cow::Borrowed`（零拷贝），非法字节返回 `Cow::Owned`（`from_utf8_lossy` U+FFFD 替换）；调用方/测试可能依赖 `matches!(cow, Cow::Borrowed(_))`，不得统一转为 `into_owned()`。`SourceFile::decode_cow` 同理由底层借用返回。
- **`decode_bytes`/`line_content_bytes`**：`line_content_bytes` 返回借用切片（无分配、无复制），仅裁剪 CR；`decode_bytes` 为 `decode_cow().into_owned()`；`SourceFile::decode_line` 组合顺序（先 trim 后 decode）不变，否则 UTF-16 CR 裁剪会出错。`SourceFile::line_content_bytes/decode_cow/decode_line` 全部 11 种编码（含别名传入 `SourceFile::from_memory(..., Some(alias))` 归一化后的行为）逐字节对拍列入 ATDD。
- **内存与依赖**：快路径使用栈上固定小缓冲（`[u8; 16]`）与静态表，不新增堆分配/全局缓存/线程局部状态；不改变 O(1) 内存约定；**零新增依赖**（不改 `Cargo.toml`/`Cargo.lock`/`package.json`）。
- **性能回归**：非 UTF-8 编码（GBK/UTF-16 等）快路径同样零分配归一化，只保留 `encoding_rs` 解码结果自身分配（从 5 次/行降到 1 次/行）；应无回退。小文件打开/`spec`/`bom_length` 路径调用 `normalize_encoding` 更快或等价，不新增初始化成本。避免全局哈希表查找增加分支；静态 `match` 编译为紧凑比较。
- **公开 API/协议**：`normalize_encoding`、`spec`、`encoding_rs_for`、`trim_line_cr`、`decode_bytes`、`decode_cow`、`bom_length`、`resolve_encoding` 等签名与返回类型不变；不改 `SUPPORTED_ENCODINGS` 元素/字段/顺序；不改 `SourceFile` 公开字段/`encoding` 字符串值/序列化与 `SourceFile` 构造协议；不改 RPC/前端/生成类型。
- **与既有未提交改动隔离（Q4）**：仅修改 `crates/loglayer-core/src/encoding.rs`（+ 本次验收测试；默认不改 `source.rs`，仅当 Q2 门槛触发才最小改 `source.rs` 的私有字段/逐行分派）与 `docs/BENCHMARKS.md` 最小追加；不触碰第 1–4 轮未提交改动（`source.rs` 既有 `latest_timestamp` 等改动、`compressed.rs`、`parallel.rs`、`stats.rs`、`text_validation.rs`、`host.rs`、`state.rs`、`docs/BENCHMARKS.md` 既有内容）、不触碰 `access.rs`/`rpc.rs`/其它 OpenSpec 变更；不 commit、不升版本、不 archive、不发布；不格式化无关文件；零新增依赖。

### 5. 验证与性能门槛（不写脆弱绝对耗时单测）

- 正确性单测（先红后绿）：枚举 `SUPPORTED_ENCODINGS` 每个 canonical id、全部旧别名（含大小写/下划线/连字符/空格/首尾空白/ASCII 全部空白字符 `\t\n\x0b\x0c\r ` / Unicode 空白/混合大小写）与原逻辑参考实现逐项等价；覆盖 Q1 测试向量（空/仅空白/1000 与 10000 字符未知/大量分隔符包裹合法别名/非 ASCII 回退）；断言静态别名表 36 个唯一键、无重复、值均在 `SUPPORTED_ENCODINGS`。`trim_line_cr` 覆盖 UTF-8/GBK/GB18030/Big5/Shift_JIS/EUC-JP/EUC-KR/Windows-1252/Windows-1251 等单字节与 UTF-16 LE/BE 的奇数长度、末尾 CR 码元、非 CR 结尾、空行、超长行、所有编码别名；`decode_cow`/`decode_bytes`/`line_content_bytes`/`SourceFile::line_content_bytes`/`SourceFile::decode_cow`/`SourceFile::decode_line` 在全部 11 种编码上用固定字节 fixture（有效、非法/替换、BOM、奇数 UTF-16、未配对代理项、空、超长、含 CRLF 行）逐字节对拍旧实现（测试内保留旧 `alias_key` 参考函数）并断言 UTF-8 有效输入为 `Cow::Borrowed`、非法为 `Cow::Owned`；断言 `encoding_rs_for`/`spec`/`bom_length`/`detect_encoding`/`resolve_encoding` 结果不漂移。
- 热路径无分配证明（确定性且不污染并行测试）：新增独立 integration test binary `crates/loglayer-core/tests/encoding_allocations.rs`，参考 `crates/loglayer-core/tests/streaming_validation_memory.rs` 使用 `#[global_allocator]` 计数 `GlobalAlloc`（`AtomicUsize` 统计 alloc/realloc 次数），该 binary **仅含一个 `#[test]` 函数**（单线程顺序执行、不 spawn 线程、无需 `--test-threads=1`），在 `std::hint::black_box` 循环前后读取计数差值：canonical id 与全部 ASCII 别名（大小写/分隔符/空白）调用 `normalize_encoding`/`trim_line_cr`/`decode_cow(valid UTF-8)` 的分配增量 MUST 为 0（每调用 0 allocs）；GBK/UTF-16 LE `decode_cow` 每调用恰好 1 次（仅解码结果 `String`）；非 ASCII 回退结果正确（可选允许 >0 分配，不以此断言语义）。不引入生产 `#[cfg(test)]` 钩子/全局缓存，不在 lib 并行单测中放 `GlobalAlloc`，不依赖 timing。
- 既有测试：`cargo test --workspace`、`cargo test -p loglayer-core --lib encoding::tests`、`cargo test -p loglayer-core --test encoding_allocations`，以及 stats/搜索/时间过滤/渲染/工作区搜索相关测试全绿。
- 性能基准（临时程序 `/tmp/opencode/bench_encoding`，Phase 3/4 复测后清理；结果追加 `docs/BENCHMARKS.md`，保留原内容）：1.3GB `/tmp/opencode/large_test.log` `SourceFile::decode_cow` 全量遍历 3 轮取中位数 **≥2× 加速**（基线 2461.0ms → 目标 ≤1230ms；直接基线 807.3ms 作为参照，目标尽量 ≤1.2s）；每行分配 4 → 0（UTF-8 有效行）；小 fixture 100k 行不回退（基线 ~9.7–9.8ms，目标 ≤基线 + 10% 噪声或 ≤5ms 且预期下降）；`normalize_encoding` 单调用 1M 次（UTF-8/GBK/UTF-16 LE）与 `trim_line_cr` 单调用耗时/分配复测（基线 2 allocs/调用 → 0）；GBK/UTF-16 LE/BE 小 fixture 不回退（分配 5 → 1 次/行，预期耗时下降）；不在单测中断言绝对耗时。

### 6. Q2 性能门槛与 `SourceFile` 私有缓存触发条件（决策写死）

1. **先只做方案 B + canonical 直接分派**（不新增 `SourceFile` 字段）。Phase 3 首次复测必须同时记录：1.3GB `SourceFile::decode_cow` 全量遍历中位数、直接基线、UTF-8/GBK/UTF-16 LE/BE 小 fixture、`normalize_encoding`/`trim_line_cr` 单调用、CountingAllocator 每行/每调用分配次数。
2. **若 1.3GB 遍历仍 > 1230ms（未达 ≥2×）**：允许且必须采用最小 `SourceFile` 私有 `encoding_kind: EncodingKind` 缓存（仅 `encoding.rs` 定义私有 enum，`source.rs` 增加一个私有字段并在逐行 `line_content_bytes`/`decode_cow` 直接按 kind 分派；`trim_line_cr`/`decode_cow` 公开函数因已有 canonical 直接分派仍保持无归一化）。这是**条件门**，Phase 3 实测未触发则不改 `source.rs`。
3. 触发时的**字段同步清单（行号基于当前工作区，实现前复核）**：
   - 字段声明：`crates/loglayer-core/src/source.rs:579-596` `SourceFile` 增加私有 `encoding_kind: EncodingKind`（不 pub、不参与任何序列化；`SourceFile` 无 `#[derive(Serialize)]`/无 serde 属性；不改变现有 public 字段）。
   - 构造点（**全部** `Self { ... }` 结构体字面量，grep `SourceFile {` 仅以下 5 处）：
     1. `open_validated` 快路径 `source.rs:856`（`inspection.encoding`/`encoding` 已是 canonical → `EncodingKind::from_canonical(&encoding)`）；
     2. `open_validated` 慢路径经 `Self::open(...)`（`source.rs:884` 附近，自动覆盖，不另写字面量）；
     3. `open` `source.rs:963`（`detection.encoding` canonical）；
     4. `from_memory` `source.rs:1003`（`from_provider` 委托 `from_memory`，自动覆盖）；
     5. `cutoff_view` `source.rs:1032`（直接复制 `self.encoding_kind`，因 `encoding = self.encoding.clone()` 不变）；
     6. `open_incremental` `source.rs:1277`（直接复制 `old.encoding_kind`；前置条件编码/换行与旧版本一致，`encoding: old.encoding.clone()`）；
   - 原地变更点：`reindex_with_encoding` `source.rs:1147-1155` 在 `self.encoding = detection.encoding` 后同步 `self.encoding_kind = EncodingKind::from_canonical_id(&self.encoding)`（或由 `detection.encoding` 派生）。
   - 不变量：私有 `EncodingKind::from_canonical_id` 只接受 canonical id（未知按 UTF-8 回退，与 `unwrap_or("utf-8")` 一致）；`from_memory`/`open`/`open_validated`/`cutoff_view`/`open_incremental`/`reindex_with_encoding` 后都必须满足 `source.encoding_kind == kind_for(&source.encoding)`，用单测逐路径断言。
   - `ScanSource`（`source.rs:524-548`）默认不存字段（`ScanSource::decode_line` 走 free function canonical 快路径已无归一化）；仅当基准证明需要才在 `ScanSource::open` 同步私有字段。
   - **协议/快照影响确认**：`FileSnapshot`（`crates/loglayer-protocol/src/rpc.rs:201`）与宿主 `state.rs:518-519` 仅读取 `SourceFile` 的 `pub encoding/encoding_label/encoding_source` 等公开字段字符串，不访问私有字段、不序列化 `SourceFile`；`SourceFile` 无 serde/Clone 派生依赖该字段；`host.rs`/`state.rs` 无需修改；运行 `npm run protocol:check` 验证生成类型无漂移。`SourceFile` 全部测试构造均经 `from_memory`/`open` 等构造器（grep 确认无测试内结构体字面量），字段同步不遗漏。
