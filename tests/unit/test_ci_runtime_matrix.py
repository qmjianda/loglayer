"""CI 运行时矩阵与本地 Node 版本的配置契约。"""

import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_PATH = REPO_ROOT / ".github" / "workflows" / "ci.yml"
NVM_PATH = REPO_ROOT / ".nvmrc"


def _ci_text() -> str:
    return CI_PATH.read_text(encoding="utf-8")


def test_nvmrc_pins_node_22():
    assert NVM_PATH.is_file()
    assert NVM_PATH.read_text(encoding="utf-8").strip() == "22"


def test_backend_matrix_covers_python_310_and_312():
    text = _ci_text()
    assert re.search(
        r"python-version:\s*\[\s*['\"]3\.10['\"]\s*,\s*['\"]3\.12['\"]\s*\]",
        text,
    ), "后端 job 需要 Python 3.10/3.12 矩阵"


def test_frontend_matrix_covers_node_20_and_22():
    text = _ci_text()
    assert re.search(
        r"node-version:\s*\[\s*['\"]20['\"]\s*,\s*['\"]22['\"]\s*\]",
        text,
    ), "前端 job 需要 Node 20/22 矩阵"


def test_release_jobs_keep_python_310_and_node_20():
    text = _ci_text()
    assert text.count("python-version: '3.10'") >= 2, "package/offline 仍应使用 Python 3.10"
    assert text.count("node-version: '20'") >= 1, "package 仍应使用 Node 20"
