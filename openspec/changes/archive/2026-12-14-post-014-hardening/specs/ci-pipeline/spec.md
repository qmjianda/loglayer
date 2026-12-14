# Spec Delta

## MODIFIED Requirements

### Requirement: 运行时版本矩阵

CI SHALL 覆盖项目声明的运行时范围：后端在 Python 3.10 与 3.12 上运行单测/集成测试与 ruff；前端在 Node 22 与 24 上运行 tsc、单测与构建。发布与平台 wheel 构建 SHALL 使用 Node 22。本地默认 Node 版本 SHALL 由 `.nvmrc` 固定为 22。

#### Scenario: 后端 Python 矩阵

- **WHEN** CI 运行后端 job
- **THEN** 同一组 pytest（unit + integration）与 ruff 在 Python 3.10 和 3.12 上分别执行
- **AND** 任一版本失败时 CI 为红

#### Scenario: 前端 Node 矩阵

- **WHEN** CI 运行前端 job
- **THEN** 同一组 tsc、vitest 与 build 在 Node 22 和 24 上分别执行
- **AND** 任一版本失败时 CI 为红

#### Scenario: 本地 Node 版本固定

- **WHEN** 开发者使用 `.nvmrc` 切换本地 Node
- **THEN** 默认使用 Node 22
- **AND** 与 CI 的 Node 22 矩阵一致

#### Scenario: 发布兼容性不变

- **WHEN** CI 构建 wheel / manylinux / 离线包或执行 release workflow
- **THEN** 这些 job 使用 Node 22
- **AND** 发布产物与本次变更前保持一致
- **AND** 不再使用已 EOL 的 Node 20

## ADDED Requirements

### Requirement: E2E 回归验证

CI SHALL 在拉取请求、手动触发与每日定时任务中运行 light e2e 套件，覆盖真实浏览器、后端服务与前端开发服务器的集成路径。

#### Scenario: PR 触发 light e2e

- **WHEN** 开发者创建或更新拉取请求
- **THEN** E2E job 安装 Playwright chromium 并执行 `npm run e2e`
- **AND** 任一 e2e 用例失败时该 job 为红

#### Scenario: 每日定时运行

- **WHEN** 到达每日定时时间且默认分支有最新提交
- **THEN** E2E job 在默认分支上运行 light e2e
- **AND** 结果可在 Actions 页面追踪

#### Scenario: 手动触发

- **WHEN** 维护者手动触发 E2E workflow
- **THEN** light e2e 立即运行
- **AND** 不需要修改代码或创建 PR
