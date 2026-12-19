# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `ColorPicker.test.tsx`：`selectedColor=null` 不抛异常且显示默认色 `#3B82F6`、默认色板选中（修复前崩溃）。
- [x] 1.2 `InputMapper.test.tsx`：颜色字段缺省时使用 schema `field.value='#ef4444'`；对象脏值不崩溃（修复前显示 `#3B82F6`）。

## 2. 实现

- [x] 2.1 `ColorPicker` 归一化 `selectedColor`，所有展示位置共用安全值。
- [x] 2.2 `InputMapper` 颜色字段按配置值 → schema 默认值 → 内置默认色选择。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-color-picker-dirty-value --strict` 通过并归档。
