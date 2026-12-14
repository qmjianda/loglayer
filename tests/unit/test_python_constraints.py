"""Python constraints 文件与 CI 引用契约。"""

import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
CONSTRAINTS = REPO_ROOT / "constraints.txt"
CI = REPO_ROOT / ".github" / "workflows" / "ci.yml"

DIRECT = {
    "fastapi",
    "uvicorn",
    "pydantic",
    "websockets",
    "psutil",
    "cachetools",
    "pluggy",
    "packaging",
    "chardet",
    "build",
    "diff-cover",
    "httpx",
    "playwright",
    "pytest",
    "requests",
    "ruff",
    "twine",
    "wheel",
}


def _lines() -> list[str]:
    return [
        line.strip()
        for line in CONSTRAINTS.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]


def test_constraints_file_format():
    assert CONSTRAINTS.is_file(), "缺少 constraints.txt"
    lines = _lines()
    assert lines, "constraints.txt 不能为空"
    pattern = re.compile(r"^[A-Za-z0-9_.-]+==[^;\s]+(?:\s*;.*)?$")
    for line in lines:
        assert pattern.match(line), f"非法约束行: {line}"


def test_direct_dependencies_are_constrained():
    names = {line.split("==", 1)[0].lower() for line in _lines()}
    missing = sorted(DIRECT - names)
    assert not missing, f"直接依赖未约束: {missing}"


def test_ci_installs_with_constraints():
    text = CI.read_text(encoding="utf-8")
    assert text.count("-c constraints.txt") >= 2, "backend/package 安装应引用 constraints"
