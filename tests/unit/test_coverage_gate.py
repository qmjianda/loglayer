"""改动行覆盖率门槛配置契约（I5 changed-lines-coverage）。"""

import json
import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
PACKAGE_JSON = REPO_ROOT / "package.json"
VITE_CONFIG = REPO_ROOT / "vite.config.ts"
CHECK_SCRIPT = REPO_ROOT / "scripts" / "check-changed-coverage.mjs"
PYPROJECT = REPO_ROOT / "pyproject.toml"
CONSTRAINTS = REPO_ROOT / "constraints.txt"
CI = REPO_ROOT / ".github" / "workflows" / "ci.yml"


def test_package_exposes_coverage_scripts():
    pkg = json.loads(PACKAGE_JSON.read_text(encoding="utf-8"))
    scripts = pkg["scripts"]
    assert scripts.get("coverage", "").startswith("node scripts/prepare-coverage.mjs")
    assert "--coverage" in scripts["coverage"]
    assert "coverage:changed" in scripts
    assert "@vitest/coverage-v8" in pkg["devDependencies"]


def test_vite_config_enables_v8_all_lcov():
    text = VITE_CONFIG.read_text(encoding="utf-8")
    assert re.search(r"provider:\s*'v8'", text), "coverage provider 应为 v8"
    assert re.search(r"reporter:\s*\[\s*'text-summary'\s*,\s*'lcov'\s*\]", text)
    assert re.search(r"all:\s*true", text), "未导入源码也必须进入覆盖率报告"


def test_check_script_normalizes_paths_and_sets_threshold():
    assert CHECK_SCRIPT.is_file(), "缺少 scripts/check-changed-coverage.mjs"
    text = CHECK_SCRIPT.read_text(encoding="utf-8")
    assert "SF:src" in text and "SF:frontend/src/" in text, "需要归一化 lcov 路径"
    assert "--fail-under" in text and "70" in text, "门槛应为 70"
    assert "COVERAGE_BASE" in text, "需要支持 CI 指定 diff 基线"


def test_diff_cover_is_a_dev_dependency_and_constrained():
    pyproject = PYPROJECT.read_text(encoding="utf-8")
    assert "diff-cover" in pyproject, "dev extras 需要 diff-cover"
    constraints = CONSTRAINTS.read_text(encoding="utf-8").lower()
    assert "diff-cover==" in constraints
    for dependency in ("chardet==", "jinja2==", "markupsafe=="):
        assert dependency in constraints, f"缺少 diff-cover 传递依赖约束: {dependency}"


def test_ci_runs_changed_coverage_on_pull_request():
    text = CI.read_text(encoding="utf-8")
    assert "coverage:changed" in text
    assert "COVERAGE_BASE" in text
    assert "fetch-depth: 0" in text, "PR coverage 需要完整历史以比较 base"
    assert "pull_request" in text
    assert "diff-cover" in text
