# Spec Delta

## ADDED Requirements

### Requirement: 废弃状态管理与查询解析工具清理

前端源码 MUST NOT 保留无引用的旧状态/工具模块：`contexts/FileContext.tsx`、`contexts/LayerContext.tsx`、`contexts/index.ts`、`utils/sqlParser.ts`；生产源码 MUST NOT 从这些模块路径导入 `FileContext`/`LayerContext`/`sqlParser`。回归契约测试 SHALL 在文件回流或生产导入恢复时失败。

#### Scenario: 旧 contexts 与 sqlParser 不回流

- **WHEN** 运行 `legacyComponentGuard.test.ts`
- **THEN** `frontend/src/contexts/` 与 `frontend/src/utils/sqlParser.ts` 均不存在
- **AND** 生产源码不出现上述模块导入路径

#### Scenario: 规则引擎等有规范依据的模块保留

- **WHEN** 执行清理
- **THEN** `rendering/ruleEngine.ts` 仍存在且其单测继续通过
- **AND** 不误删规范要求的通用规则引擎
