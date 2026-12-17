# Tasks

## 1. 验收测试（先红）

- [x] 1.1 InspectorFileHeader 连续复制旧定时器不提前清除新成功状态。
- [x] 1.2 useLayerManagement 连续保存旧定时器不提前清除新已保存状态。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 两处反馈定时器使用 ref 管理，重触发前清理并卸载清理。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-feedback-timer-cleanup --strict` 通过并归档。
