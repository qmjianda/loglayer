# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_json_numeric_equality.py`：`1`/`1.0`/`1e0` 互相等价；`1.5` 不匹配；字符串 `"1.0"` 仍按字符串比较；大整数不抛错。
- [x] 1.2 前端渲染器测试：同样的数值等价；字符串不按数值比较；非数字输入不匹配。先确认失败（红）。

## 2. 实现

- [x] 2.1 后端 `_equals` 数值分支改为有限浮点数值比较。
- [x] 2.2 前端 `equalsValue` 数值分支用现有 `NUMBER_PATTERN` 校验后按 Number 比较。

## 3. 验证与收尾

- [x] 3.1 目标 pytest/vitest 先红后绿；全量 pytest 与 `npm test` 通过
- [x] 3.2 `ruff`、`tsc`、`lint`、`format:check`、`build` 通过
- [x] 3.3 `openspec-cn validate fix-json-numeric-equality --strict` 并归档，主规范纳入同一 PR
