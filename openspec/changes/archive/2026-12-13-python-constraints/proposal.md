# Proposal

## Why

`pyproject.toml` 的 Python 依赖只有下限，CI/发布每次 `pip install -e ".[dev]"` 都会解析当时的最新版本；同一 commit 在不同时间可能得到不同环境。缺少 constraints 文件导致不可复现与隐性升级风险。

## What Changes

- 新增 `constraints.txt`：从当前全绿环境生成 runtime + dev 依赖闭包的精确版本。
- CI 后端与 package job 的 `pip install` 增加 `-c constraints.txt`。
- 新增 `tests/unit/test_python_constraints.py`：
  - constraints 文件格式合法；
  - 项目直接依赖均在约束中；
  - CI 安装命令引用 constraints。
- 不升级任何依赖；不引入 uv/pip-tools 等新工具。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `ci-pipeline`: 新增“Python 依赖约束锁定”要求。

## Impact

- 新增 `constraints.txt`
- `.github/workflows/ci.yml`
- 新增 `tests/unit/test_python_constraints.py`
- 发布产物不变；后续月度刷新 constraints
