# Proposal

## Why

图层配置校验统一用 JavaScript `RegExp` 判断“正则是否非法”。但部分图层的正则实际由后端 Python / ripgrep 执行，支持 `(?i)` 内联标志、`(?P<name>...)` 命名组等 JS 不支持的语法；用户输入合法后端正则时会看到错误的“正则表达式无效”提示。渲染层（HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT）确实在浏览器执行，仍应使用 JS 校验。

## What Changes

- 正则校验区分执行引擎：FILTER / TRANSFORM / TIME_RANGE / JSON_FIELD 为后端引擎，遇到已知非 JS 构造时跳过 JS 语法判定；HIGHLIGHT / ROWTINT / JSON_FIELD_HIGHLIGHT 保持 JS 严格校验。
- 保留普通非法正则（如 `[`）的提示；后端最终仍会在执行时报告真正无法编译的表达式。
- 新增测试覆盖后端图层 Python/Rust 语法不误报、前端图层同语法仍提示、普通非法正则仍提示。

## Capabilities

### New Capabilities

- `regex-validation-engine`: 按图层执行引擎选择正则校验策略。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/utils/layerValidation.ts`、`frontend/src/utils/layerValidation.test.ts`
