"""CI 运行时矩阵、Actions 运行时与 e2e workflow 的配置契约。"""

import json
import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_PATH = REPO_ROOT / ".github" / "workflows" / "ci.yml"
RELEASE_PATH = REPO_ROOT / ".github" / "workflows" / "release.yml"
E2E_PATH = REPO_ROOT / ".github" / "workflows" / "e2e.yml"
NVM_PATH = REPO_ROOT / ".nvmrc"
PACKAGE_PATH = REPO_ROOT / "package.json"


def _ci_text() -> str:
    return CI_PATH.read_text(encoding="utf-8")


def _workflow_texts() -> str:
    paths = (CI_PATH, RELEASE_PATH, E2E_PATH)
    return "\n".join(path.read_text(encoding="utf-8") for path in paths if path.is_file())


def test_nvmrc_pins_node_22():
    assert NVM_PATH.is_file()
    assert NVM_PATH.read_text(encoding="utf-8").strip() == "22"


def test_backend_matrix_covers_python_310_and_312():
    text = _ci_text()
    assert re.search(
        r"python-version:\s*\[\s*['\"]3\.10['\"]\s*,\s*['\"]3\.12['\"]\s*\]",
        text,
    ), "后端 job 需要 Python 3.10/3.12 矩阵"


def test_frontend_matrix_covers_node_22_and_24():
    text = _ci_text()
    assert re.search(
        r"node-version:\s*\[\s*['\"]22['\"]\s*,\s*['\"]24['\"]\s*\]",
        text,
    ), "前端 job 需要 Node 22/24 矩阵"


def test_release_jobs_use_python_310_and_node_22():
    text = _ci_text()
    assert text.count("python-version: '3.10'") >= 2, "package/offline 仍应使用 Python 3.10"
    assert text.count("node-version: '22'") >= 1, "package 应使用 Node 22"
    assert "node-version: '20'" not in text, "不应继续使用已 EOL 的 Node 20"


def test_package_engines_require_node_22_12():
    data = json.loads(PACKAGE_PATH.read_text(encoding="utf-8"))
    assert data["engines"]["node"] == ">=22.12.0"


def test_e2e_workflow_exists_and_is_ci_ready():
    assert E2E_PATH.is_file(), "缺少独立的 e2e workflow"
    text = E2E_PATH.read_text(encoding="utf-8")
    for token in (
        "pull_request",
        "schedule",
        "workflow_dispatch",
        "npm run e2e",
        "playwright install",
    ):
        assert token in text, f"e2e workflow 缺少 {token}"
    assert re.search(r"node-version:\s*['\"]22['\"]", text), "e2e 应使用 Node 22"


def test_actions_use_node_24_runtimes():
    text = _workflow_texts()
    for action in (
        "actions/checkout@v7",
        "actions/setup-node@v7",
        "actions/setup-python@v7",
        "actions/upload-artifact@v7",
        "actions/download-artifact@v8",
    ):
        assert action in text, f"workflow 应升级到 {action}"

    for old_action in (
        "actions/checkout@v4",
        "actions/setup-node@v4",
        "actions/setup-python@v5",
        "actions/upload-artifact@v4",
        "actions/download-artifact@v4",
    ):
        assert old_action not in text, f"workflow 不应继续使用 {old_action}"


def test_release_actions_use_node_24_runtimes():
    text = RELEASE_PATH.read_text(encoding="utf-8")
    for action in (
        "docker/setup-buildx-action@v4",
        "docker/login-action@v4",
        "docker/metadata-action@v6",
        "docker/build-push-action@v7",
        "softprops/action-gh-release@v3",
    ):
        assert action in text, f"release workflow 应升级到 {action}"
