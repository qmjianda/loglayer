# Tasks

## 1. 规格与验收测试（红）

- [x] 1.1 新增核心单测：二进制检查开放 `extract-printable-strings-v1` 策略且 `convertible=true`；提取输出符合 `strings -a` 规则（最短 4、空格/Tab 保留、短串丢弃、EOF 串）。
- [x] 1.2 新增核心单测：可打印片段跨 `STREAM_CHUNK_BYTES` 边界输出一致；取消返回 `Cancelled` 且无残留产物；记录 `policyId`/`extractedStrings`/哈希正确、原文件不变。
- [x] 1.3 新增本地 `ConversionService` 单测：接受提取策略并成功产出派生文件。
- [x] 1.4 新增/更新前端 `InvalidLogFileDialog` 测试：二进制检查展示兜底策略并携带策略 ID 提交转换、打开派生文件；通用策略标签文案。
- [x] 1.5 新增 e2e 用例：ELF 风格二进制打开显示“看起来是二进制文件”，确认后生成可查看/搜索的派生文本并保留来源追溯；更新旧策略标签定位。运行红灯确认失败。

## 2. 核心实现

- [x] 2.1 `crates/loglayer-core/src/text_validation.rs` 新增策略常量/标签/描述与 `is_supported_conversion_policy`，二进制检查两处分支统一返回提取策略、`convertible=true`、快照与 `policy_id`。
- [x] 2.2 实现有界流式 `StringsExtractor`（pending ≤ 3 字节 + emitting 流式写出、64KiB 取消检查、跨块状态衔接、输出哈希/条数统计）。
- [x] 2.3 `convert_log_file_snapshot` 支持双策略分支，复用快照哈希/身份校验/原子发布/输出严格校验；记录 `policyId` 与 `replacements.extractedStrings/total`。

## 3. 本地宿主与前端

- [x] 3.1 `crates/loglayer-local/src/conversion.rs` 接受新策略（复用核心策略校验）。
- [x] 3.2 `frontend/src/components/InvalidLogFileDialog.tsx` 策略标签改“转换策略”、有损提示通用化、不可转换提示修正；保持现有确认/取消/异步栅栏行为。

## 4. 验证与文档

- [x] 4.1 核心/本地单测、前端 Vitest、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`cargo check --workspace` 通过。
- [x] 4.2 全量 `cargo test --workspace` 与协议生成/校验无漂移；按环境运行 light e2e 或说明未执行原因。
- [x] 4.3 更新本 tasks 勾选并运行 `npx --yes openspec-cn validate --strict` 通过；不修改版本号/不发布。
