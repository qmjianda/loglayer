# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_ci_runtime_matrix.py`：断言后端矩阵含 Python 3.10/3.12、前端矩阵含 Node 20/22。
- [x] 1.2 同文件：断言 `.nvmrc` 为 22；`package`/`manylinux`/`offline` 仍使用 Python 3.10 / Node 20。
- [x] 1.3 运行测试确认失败（红，3 failed / 1 passed）。

## 2. 实现

- [x] 2.1 新增 `.nvmrc`（22）。
- [x] 2.2 `ci.yml` 后端 job 改为 Python 3.10/3.12 矩阵。
- [x] 2.3 `ci.yml` 前端 job 改为 Node 20/22 矩阵。
- [x] 2.4 保持 `package`/`manylinux`/`offline` 的 3.10/20 不变。
- [x] 2.5 运行配置契约测试转绿（4 passed）。

## 3. 验证

- [x] 3.1 `python3 -m pytest tests/unit/test_ci_runtime_matrix.py -q`（4 passed）
- [x] 3.2 `python3 -m pytest -q` 全绿（306 passed / 29.86s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 人工检查 `ci.yml` YAML 结构（PyYAML 解析通过；matrix 引用正确）
- [ ] 3.5 推送后观察 CI：Python 3.12 / Node 22 矩阵腿全绿（用户侧，本地无法执行 GitHub Actions）

## 4. 收尾

- [x] 4.1 `openspec-cn validate runtime-matrix --strict`
- [x] 4.2 归档变更
