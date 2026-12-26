# Spec Delta

## ADDED Requirements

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
