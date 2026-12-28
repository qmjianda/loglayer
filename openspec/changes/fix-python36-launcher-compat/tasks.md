# Tasks

## 1. 先红

- [x] 1.1 增加 Python 3.6 语法/元数据断言测试（初始 `Requires-Python: >=3.10` 失败）。

## 2. 实现

- [x] 2.1 `python/loglayer/cli.py` 改为 3.6 语法（`typing` 注解，无 future annotations）。
- [x] 2.2 `pyproject.toml`：`requires-python = ">=3.6"` + 3.6–3.9 分类器。
- [x] 2.3 CI 增加 `python:3.6-slim` 导入/执行看护；文档更新最低 Python 版本。

## 3. 验证

- [x] 3.1 单测、wheel 构建/twine check、venv 安装、verify.sh、openspec strict 校验通过。
- [ ] 3.2 PR CI + light E2E 全绿后合并并归档变更。
