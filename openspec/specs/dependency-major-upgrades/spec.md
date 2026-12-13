# dependency-major-upgrades Specification

## Purpose
TBD - created by archiving change dependency-major-upgrades. Update Purpose after archive.

## Requirements

### Requirement: 大版本升级必须保持构建与测试绿

依赖大版本升级后 SHALL 通过 `tsc`、生产构建、lint、全量 vitest 与 e2e；不得通过放宽类型检查、删除测试或引入 `any` 绕过兼容问题。

#### Scenario: 单项升级

- **WHEN** 升级某个依赖的大版本
- **THEN** `npx tsc --noEmit` 与 `npm run build` MUST 通过
- **AND** 相关测试 MUST 保持通过

#### Scenario: 无法兼容

- **WHEN** 某依赖升级需要大范围业务改写或无法在合理改动内通过
- **THEN** MUST 回退该项并记录原因
- **AND** 已完成的其他升级不受影响

### Requirement: Node 运行时版本与工具链匹配

Vite/TypeScript 升级后 `engines.node` SHALL 与工具链最低要求一致，CI 使用的 Node 版本 MUST 满足该要求。

#### Scenario: 版本声明

- **WHEN** 查看 `package.json` 与 CI 配置
- **THEN** Node 版本声明一致且满足 Vite 最低要求
