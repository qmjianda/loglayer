# Tasks

## 1. 验收测试（先红）

- [x] 1.1 sync_layers 非法 payload（`{}`、缺 type、非对象项、null）返回 False 且旧图层/实例不变。
- [x] 1.2 sync_decorations 非法 payload 返回 False 且旧图层/渲染实例不变。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 增加图层 payload 校验，先构建实例后提交状态。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过（前端无改动仍跑门槛）。
- [x] 3.3 相关集成/api 校验测试通过。
- [x] 3.4 `openspec-cn validate fix-atomic-layer-sync --strict` 通过并归档。
