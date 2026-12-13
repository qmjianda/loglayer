# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_python_constraints.py`：constraints 文件存在、非空、每行 `name==version`。
- [x] 1.2 同文件：runtime + dev 直接依赖均被约束。
- [x] 1.3 同文件：CI backend/package 安装命令包含 `-c constraints.txt`。
- [x] 1.4 运行测试确认失败（红，CI 未引用 constraints）。

## 2. 实现

- [x] 2.1 从当前环境生成 `constraints.txt`（48 个 runtime + dev 闭包包）。
- [x] 2.2 `ci.yml` backend/package 的 pip install 加 `-c constraints.txt`。
- [x] 2.3 运行测试转绿（3 passed）。

## 3. 验证

- [x] 3.1 `python3 -m pytest tests/unit/test_python_constraints.py -q`（3 passed）
- [x] 3.2 `python3 -m pytest -q` 全绿（312 passed / 29.39s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 人工检查 constraints 直接依赖版本与 `pip show` 一致

## 4. 收尾

- [x] 4.1 `openspec-cn validate python-constraints --strict`
- [x] 4.2 归档变更
