# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `registry.test.ts` 新增“同内容同配置同计划签名不同图层类型不串用缓存”用例并确认修复前失败。

## 2. 实现

- [x] 2.1 `renderLayers` 缓存 key 包含 `types`，保留预计算签名路径。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-render-cache-type-collision --strict` 通过并归档。
