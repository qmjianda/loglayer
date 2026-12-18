# Tasks

## 1. 验收测试（先红）

- [x] 1.1 首个匹配命令禁用、第二个可用时默认选中可用项并支持直接 Enter 执行（修复前红）。

## 2. 实现

- [x] 2.1 CommandPalette 选中索引校正跳过禁用项，过滤变化时依赖完整命令列表。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-command-palette-disabled-selection --strict` 通过并归档。
