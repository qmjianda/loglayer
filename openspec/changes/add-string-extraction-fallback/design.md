## 方案概述

复用现有 `invalid-log-file-conversion` 的检查、快照确认、流式转换与原子发布通道，新增一个转换策略 `extract-printable-strings-v1`，作为被判定为二进制文件的兜底转换。检查结果仍返回 `status="binary"`，因此直接打开路径继续失败、不会自动转换；但 `convertible=true` 并附带该策略，前端确认后经现有 `convert_invalid_log` RPC 触发提取。

## 语义（对齐 GNU `strings -a` 默认行为）

参考实现：GNU binutils `strings` 默认参数（`-a`、最短长度 4、默认单字节编码）。实测默认规则为：

- 可打印字节集合：ASCII `0x20..=0x7E` 加 Tab `0x09`（空格与 Tab 保留在字符串内；换行、回车、垂直制表、换页、NUL、控制字符及 `>= 0x80` 字节均为分隔符）。
- 连续可打印字节长度 `>= 4` 才输出；每条结果后追加 `\n`。
- 不做编码检测或解码（因此 UTF-16 宽字符不会自动提取；与默认 `strings -a` 一致，后续如有需要可另加编码模式策略）。
- 输出为纯 ASCII + Tab + 换行，天然是严格合法、无 BOM、无 NUL 的 UTF-8。
- 不做偏移/文件名前缀，不修改源文件；典型等价命令为 `strings -a core.log > core.strings.txt`。

选择自研流式提取器而不调用系统 `strings` 或引入 crate：

- 需要与现有快照哈希校验、取消、大小截止点、受管临时文件、原子发布、输出哈希与来源记录深度集成；外部进程无法直接复用这些不变量。
- 跨平台单二进制/内嵌宿主不应依赖系统 binutils。
- 算法是简单有界状态机（见下），无需为此引入额外依赖。

## 核心实现（`crates/loglayer-core/src/text_validation.rs`）

- 常量 `EXTRACT_STRINGS_POLICY_ID = "extract-printable-strings-v1"`、`STRINGS_MIN_LENGTH = 4`，并导出 `is_supported_conversion_policy`。
- 检查：`inspect_internal` 的两处二进制分支（`invalid_bytes==0 && nul_count==0` 但命中二进制签名；以及主编码失败后 `classify_binary` 命中）统一改为返回 `convertible=true`、`policies=[strings 策略]`、`policy_id=Some(EXTRACT_STRINGS_POLICY_ID)`，`status` 与 `reason` 保持原有二进制判定结果。
- `StringsExtractor`：
  - 状态：`pending` 最多保存 `STRINGS_MIN_LENGTH - 1` 个字节、`emitting` 标志、可选 writer/SHA-256、取消回调；不缓存完整字符串或文件，峰值堆内存 O(1)（除固定读写缓冲）。
  - 扫描到连续可打印字节段时：已处于 emitting 则直接流式写出；否则与 pending 合并达到 4 字节后写出并进入 emitting；段结束时若 emitting 则写 `\n` 并计数，否则丢弃 pending。
  - 每 64KiB 检查一次取消；分块边界只由 pending/emitting 状态衔接，与整段读取结果一致。
- `convert_log_file_snapshot`：
  - 策略校验改为 `is_supported_conversion_policy`；保留快照身份校验、预检哈希、流式重读哈希比对、已发布前源文件身份复核与原子发布。
  - 按策略选择 `StreamScanner`（替换非法字节/NUL）或 `StringsExtractor`；两者输出统一为 `ConversionStats`（输出字节数/哈希，以及策略计数）。
  - 记录 `replacements`：替换策略仍为 `{invalidBytes,nulCount,total}`；提取策略为 `{extractedStrings,total}`，`policyId` 为提取策略 ID，其他来源快照/哈希字段不变。
  - 空提取结果产生合法空文件（0 字节，严格校验通过）。
- 本地 `ConversionService::submit` 使用同一 `is_supported_conversion_policy`，接受提取策略。

## 前端（`InvalidLogFileDialog.tsx`）

- 直接复用 `convertible` + `policies` 通用渲染：二进制结果现在自动显示策略下拉框和可点击的“创建副本并打开”。
- 将“损坏字节处理策略”标签改为“转换策略”；有损提示改为通用措辞“此操作有损，派生副本可能与原文不一致；原始文件仍保留用于核对。”
- `convertible=false` 分支（编码不匹配等）的拒绝文案去掉“被判为二进制”的旧说法。

## 风险与边界

- 主动对抗：超长可打印串不能导致内存线性增长（emitting 后按块写出）；跨 1MiB 分块边界的 4 字节阈值不能误判（pending/emitting 状态跨块保持）；取消/快照变化/源文件替换仍必须拒绝并清理临时产物；输出必须继续通过 `verify_derived_output`（无 BOM/NUL/非法 UTF-8）；记录元数据不得跟随符号链接（现有逻辑复用）。
- 提取结果会丢失上下文并可能混入机器码中的伪字符串；策略 `lossy=true`，UI 与记录明确标注，原文件不变。

## 验收测试（先红后绿）

- 核心单测：二进制检查开放提取策略；提取输出与 GNU `strings` 规则一致（最短 4、Tab/空格保留、短串丢弃、EOF 串）；跨 `STREAM_CHUNK_BYTES` 分块边界一致；取消清理产物；记录 `policyId`/`replacements`/哈希与源文件不变。
- 本地单测：`ConversionService` 接受提取策略并成功产出派生文件。
- 前端组件测试：二进制检查展示提取策略并可提交，打开派生文件。
- e2e：打开 ELF 风格二进制出现“看起来是二进制文件”对话框，确认后生成派生文本，可查看/搜索来源可追溯，原文件不变。
