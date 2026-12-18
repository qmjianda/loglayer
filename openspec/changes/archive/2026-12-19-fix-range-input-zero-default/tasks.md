# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `InputMapper.test.tsx` 覆盖 opacity=0 滑块与读数为 0（修复前滑块 100 失败）。
- [x] 1.2 覆盖缺值使用 field.value=20 及越界 999 夹到 50（修复前 50/读数不一致失败）。

## 2. 实现

- [x] 2.1 range 控件计算有效值并夹取，滑块与读数共用。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-range-input-zero-default --strict` 通过并归档。
