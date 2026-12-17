# Tasks

## 1. 验收测试（先红）

- [x] 1.1 非有限间隔（NaN/Infinity）不启动轮询。
- [x] 1.2 慢请求乱序返回时保留最新请求结果。
- [x] 1.3 运行目标测试确认先红。

## 2. 实现

- [x] 2.1 清洗 refresh_interval，增加请求序号与卸载取消保护。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-plugin-widget-poll-race --strict` 通过并归档。
