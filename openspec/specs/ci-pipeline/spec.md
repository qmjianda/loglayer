# ci-pipeline Specification

## Purpose

定义 LogLayer 的 CI（GitHub Actions）质量验证策略：每次推送与 PR 自动运行后端与前端验证，任何一步失败即标记为红；大文件相关测试在 CI 中经可复现的降级样本运行；搜索测试复用仓库内 ripgrep 二进制，不依赖 CI 环境自带的系统 `rg`。

## Requirements

### Requirement: CI 自动验证

系统 SHALL 在 GitHub Actions 中为每次推送与 PR 自动运行质量验证，覆盖后端单测/集成测试、前端类型检查/单测/构建，任何一步失败即标记为红。

#### Scenario: 推送到 main 分支触发验证

- **WHEN** 代码推送到 `main` 分支
- **THEN** CI 自动运行后端 `pytest`（unit + integration）与前端 `tsc && vitest && vite build`
- **AND** 任一失败时 CI 状态为红，且输出可定位的失败步骤

#### Scenario: 创建 PR 触发验证

- **WHEN** 开发者创建或更新一个 PR
- **THEN** CI 在 PR 上自动运行与推送相同的验证
- **AND** PR 页面可见验证状态，作为合并前置信号

### Requirement: 大文件测试降级样本

系统 SHALL 在 CI 中生成可复现的大日志测试样本（如 100MB 量级），替代 gitignored 的 1.3GB `large_test.log`，使大文件相关测试在 CI 环境可运行。

#### Scenario: CI 生成降级样本

- **WHEN** CI 需要运行大文件渲染相关测试
- **THEN** 系统经 `python tests/benchmarks/gen_big_file.py` 生成降级样本
- **AND** 测试使用该样本而非依赖本机 1.3GB 文件

### Requirement: ripgrep 二进制注入

系统 SHALL 在 CI 中复用 `bin/<platform>/rg` 二进制（或等效注入策略），使搜索相关测试不依赖 CI 环境自带的系统 `rg`。

#### Scenario: CI 中运行搜索测试

- **WHEN** CI 运行依赖 ripgrep 的测试
- **THEN** 系统经 conftest 的 `rg_path` fixture 解析到仓库内二进制
- **AND** 搜索测试在 CI 与本地行为一致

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

### Requirement: Python 依赖约束锁定

仓库 SHALL 提供 `constraints.txt`，固定当前全绿环境的 runtime + dev 依赖闭包版本；CI 后端测试与 wheel 构建的 `pip install` MUST 使用 `-c constraints.txt`，避免同一 commit 因时间推移解析到不同依赖版本。

#### Scenario: CI 安装使用 constraints

- **WHEN** CI 后端或 package job 安装 `.[dev]`
- **THEN** 命令包含 `-c constraints.txt`
- **AND** 安装版本与 constraints 一致

#### Scenario: 直接依赖均被约束

- **WHEN** 读取 `constraints.txt`
- **THEN** `pyproject.toml` 的 runtime 与 dev 直接依赖均以 `name==version` 出现
- **AND** 传递依赖也被固定

#### Scenario: 月度刷新

- **WHEN** 维护者升级依赖并确认测试全绿
- **THEN** 重新生成 `constraints.txt`
- **AND** 不修改无关依赖的版本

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

### Requirement: CI 不依赖已移除的 Python 工程文件

CI 工作流（`ci.yml`、`e2e.yml`、`heavy-e2e.yml`）在安装测试依赖时 MUST NOT 启用依赖 `requirements.txt`/`pyproject.toml` 的 pip 缓存；仓库已移除 Python 后端，Python 测试工具（pytest/playwright/requests/diff-cover）应显式安装且不得因缺少 Python 项目文件让 job 在安装阶段失败。

#### Scenario: PR 触发 light E2E 与覆盖率 job

- **WHEN** 开发者创建或更新 PR，`E2E` 与 `CI` 的 coverage job 启动
- **THEN** `actions/setup-python` 步骤不因缺少 `requirements.txt`/`pyproject.toml` 失败
- **AND** 后续安装 Playwright/pytest 或 diff-cover 的步骤正常执行

#### Scenario: 定时大文件专项同样不依赖 Python 项目文件

- **WHEN** `heavy-e2e.yml` 手动或定时启动
- **THEN** Python 初始化步骤不启用 pip 缓存且成功完成

### Requirement: Windows 上 Rust 单测遵守文件映射限制

Rust 单测 MUST 在 Windows runner 上通过：会话持有的 `mmap` 文件在映射释放前不得被测试截断或改写（`ERROR_USER_MAPPED_FILE`）；仅 Unix 可验证的“打开期间原地重写/替换”场景用 `#[cfg(unix)]` 标注并说明平台限制，跨平台核心路径（版本变化、关闭重开竞态、书签追加/悬空锚点）保持可执行断言。

#### Scenario: Windows 运行 cargo test

- **WHEN** CI 在 windows-latest 运行 `cargo test --workspace`
- **THEN** 版本指纹、关闭后立即重开、书签锚点等用例全部通过且无 `ERROR_USER_MAPPED_FILE` 失败
- **AND** Unix 上原地重写/截断/替换检测与书签悬空用例仍正常执行

#### Scenario: 不降低 Unix 覆盖

- **WHEN** CI 在 ubuntu-latest 运行 `cargo test --workspace`
- **THEN** `rewrite_truncate_and_replace_detect_changes` 与书签原地替换悬空断言仍执行并通过
