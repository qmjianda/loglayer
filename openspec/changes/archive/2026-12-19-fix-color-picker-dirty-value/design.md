# Design

## Context

`ColorPicker` 是图层动态配置表单的颜色控件，`selectedColor` 由 `InputMapper` 从图层配置传入。图层配置可来自工作区持久化（`.loglayer/`）或旧版本数据，没有类型保证；`utils/storage.ts` 的读取边界会过滤整条非法图层，但单个字段仍可能是 `null`/对象/空串。渲染期直接调用字符串方法会使配置区白屏。

## Decisions

- 在 `ColorPicker` 内部做最后一道防线：`typeof selectedColor === 'string' && trim()` 才使用，否则回退 `#3b82f6`；`displayHex`、`aria-pressed`、`input[type=color]`、色块背景全部改用 `safeSelectedColor`，避免同一脏值在不同位置表现不一致。
- 不在此处校验 HEX 合法性：用户输入非法 HEX 由既有 `hexDraft` + `aria-invalid` 流程处理；持久化中的非 6 位颜色保持既有浏览器行为，避免额外语义变更。
- `InputMapper` 颜色字段与上一轮 `range` 控件保持一致的选择顺序：配置值优先，其次 schema 默认值，最后内置默认色；只接受非空字符串。

## Risks

- 低：仅展示层归一化，`onChange` 写回值不变；脏值测试 + 全量门禁 + 相关 e2e 覆盖。
