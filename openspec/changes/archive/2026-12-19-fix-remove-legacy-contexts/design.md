# Design

## Context

参考旧架构文档，FileContext/LayerContext 是早期全局 Context 方案；后续 `useFileManagement`/`useLayerManagement` + `searchStore` 等 store 已接管状态，全仓 grep 无引用；sqlParser 无任何调用与测试。保留死代码增加维护/误用风险，且 sqlParser 的实现与现在默认字面量搜索语义冲突。

## Decisions

- 直接删除旧 contexts 目录与 sqlParser，不保留 deprecated 壳。
- 将路径与模块名并入既有 `legacyComponentGuard.test.ts`，统一守卫已清理的 legacy 组件/状态/工具。
- `rendering/ruleEngine.ts` 仍为 `layer-system-v2` 规范要求的通用规则引擎并由测试覆盖，保留不删。

## Risks

- 低：tsc/lint/build、全量 vitest 与相关 e2e 验证无断链。
