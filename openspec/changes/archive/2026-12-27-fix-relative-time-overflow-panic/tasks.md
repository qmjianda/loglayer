# Tasks

## 1. 复现（红）

- [x] 1.1 相对时间配置安全测试加入 `days/100000000`（now 与 latest）；初始 panic `NaiveDateTime - TimeDelta overflowed`。

## 2. 实现

- [x] 2.1 使用 `Duration::try_milliseconds` + `base.checked_sub_signed`，越界返回 `Ok(None)` no-op。

## 3. 验证

- [x] 3.1 相对时间测试通过，既有非法/合法/exclude_older 场景保持。
- [x] 3.2 `cargo test --workspace`（213 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
