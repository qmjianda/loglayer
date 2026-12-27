# Tasks

## 1. 复现（红）

- [x] 1.1 `time::tests::invalid_timezone_offsets_are_rejected_consistently`：旧代码接受 `+24:00`/`+23:60`/`+99:99`/`+2400`/`+0860` 并换算日期。
- [x] 1.2 `layers::tests::time_range_filter_invalid_offset_bound_is_not_silently_shifted`：旧代码非法偏移边界按偏移后时间裁掉全部行。
- [x] 1.3 `layerValidation.test.ts`：旧检查对 `123`/`1.5`/`-1705312200`/`1e9` 等后端不支持数值不报错。
- [x] 1.4 运行目标测试确认全部先红失败。

## 2. 实现

- [x] 2.1 `time.rs` 新增共享 `valid_timezone_offset_parts`，`parse_offset` 两个分支校验小时/分钟范围。
- [x] 2.2 `fast_parse_date_time_at` 对形状完整的越界偏移返回 `None`，保持 `iso`/`auto` 与参考解析一致。
- [x] 2.3 `layerValidation.ts` 新增 `UNIX_BOUND_PATTERN`，`isValidTimeBound` 仅接受 10/13 位 Unix 数值边界。

## 3. 验证

- [x] 3.1 目标测试转绿；全量 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 与目标 vitest 通过。
- [x] 3.3 `openspec-cn validate fix-time-offset-bound-validation --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI + light E2E 全绿后合并。
