# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `StatusBar.test.tsx`：行数显示中文“100 行”、大小显示“大小：1.5 KB”，不出现 `Lines` / `Size:`。
- [x] 1.2 `useLayerManagement.test.ts`：`addLayer(LEVEL)` 默认名称为“等级”。
- [x] 1.3 更新 e2e 断言：`test_cache_reopen_ui.py` 与 `test_reconnect_recovery.py` 使用中文/统一术语。
- [x] 1.4 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 `StatusBar.tsx` 行数/大小标签中文化。
- [x] 2.2 `useLayerManagement.ts` `LAYER_SHORT_NAMES.LEVEL = '等级'`。
- [x] 2.3 `HelpPanel.tsx`、`README.md` 统一“等级”术语并清理过期“日志级别统计”文案。
- [x] 2.4 核对 D19（FilterBar 空态规格与测试一致），记录结果。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（cache reopen / reconnect / right inspector）通过。
- [x] 3.4 `openspec-cn validate fix-ui-copy-consistency --strict` 通过并归档。
