# Design

## Context

当前环境是 302/309 个 pytest 全绿的基线。`pyproject.toml` 的依赖只有下限；CI 与 package job 直接 `pip install -e ".[dev]"`。

## Decisions

1. **从已安装环境计算依赖闭包**
   - 解析 `pyproject.toml` 的 `project.dependencies` 与 `optional-dependencies.dev`；
   - 用 `importlib.metadata.requires()` 递归展开传递依赖；
   - 用 `importlib.metadata.version()` 写 `name==version`；
   - 平台缺失的包跳过（如 Windows-only 包），不阻塞 Linux 生成。

2. **constraints 只锁版本，不改解析策略**
   - 保留 `pyproject.toml` 作为依赖声明来源；
   - constraints 作为 CI/发布的附加约束，不引入 pip-tools/uv。

3. **CI 接入范围**
   - backend job 与 package job 的 `pip install -e ".[dev]"` 加 `-c constraints.txt`；
   - manylinux/offline 不变（不重新解析项目依赖）。

4. **配置契约测试**
   - 不联网安装；只校验文件格式、直接依赖覆盖与 CI 命令文本。
   - 避免测试依赖 PyYAML。

## Test Strategy

- `tests/unit/test_python_constraints.py`：格式、直接依赖、CI 引用。
- `python3 -m pytest -q`、`ruff` 回归。
- 本地 `pip install -e ".[dev]" -c constraints.txt --dry-run` 人工验证（如网络可用）。

## Risks / Trade-offs

- **平台差异**：Linux 生成的 constraints 可能缺少 Windows-only 包；CI Windows package job 仍可解析缺失包。后续可在 Windows 环境补充。
- **过期**：constraints 需要月度刷新；测试只能保证格式与引用，不能保证与 PyPI 最新一致。
- **不锁哈希**：只锁版本，不引入 `--require-hashes`，避免维护成本。
