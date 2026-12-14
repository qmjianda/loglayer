"""发布工具单元测试：版本来源读取、一致性校验与同步。"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from tools.release import collect_versions, check_versions, main, sync_version


PACKAGE_JSON = """{
  "name": "loglayer",
  "private": true,
  "version": "{version}"
}
"""

PACKAGE_LOCK = """{
  "name": "loglayer",
  "version": "{version}",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "": {
      "name": "loglayer",
      "version": "{version}",
      "dependencies": {
        "demo": "^1.0.0"
      }
    },
    "node_modules/demo": {
      "version": "0.1.4",
      "resolved": "https://registry.npmjs.org/demo/-/demo-0.1.4.tgz"
    }
  }
}
"""

BACKEND_INIT = '''"""LogLayer backend package."""

__version__ = "{version}"
'''

README = """# LogLayer

<p align="center">
  <a href="https://img.shields.io/badge/version-{version}-blue"><img src="https://img.shields.io/badge/version-{version}-blue" alt="Version {version}"></a>
</p>
"""

AGENTS = """# AGENTS

- **版本同步**：`package.json` version 与后端 `__version__` 手工同步（当前 {version}）。
"""


def _render(template: str, version: str) -> str:
    return template.replace("{version}", version)


def _write_tree(root: Path, version: str = "0.1.4") -> None:
    (root / "backend" / "loglayer").mkdir(parents=True)
    (root / "package.json").write_text(_render(PACKAGE_JSON, version), encoding="utf-8")
    (root / "package-lock.json").write_text(_render(PACKAGE_LOCK, version), encoding="utf-8")
    (root / "backend" / "loglayer" / "__init__.py").write_text(
        _render(BACKEND_INIT, version), encoding="utf-8"
    )
    (root / "README.md").write_text(_render(README, version), encoding="utf-8")
    (root / "AGENTS.md").write_text(_render(AGENTS, version), encoding="utf-8")


def test_collect_versions_reads_all_sources(tmp_path):
    _write_tree(tmp_path)

    versions = collect_versions(tmp_path)

    assert set(versions) == {
        "package.json",
        "package-lock.json",
        "backend/loglayer/__init__.py",
        "README.md",
        "AGENTS.md",
    }
    assert set(versions.values()) == {"0.1.4"}
    assert check_versions(tmp_path) == []


def test_check_versions_reports_mismatch(tmp_path):
    _write_tree(tmp_path)
    readme = tmp_path / "README.md"
    readme.write_text(_render(README, "0.1.5"), encoding="utf-8")

    problems = check_versions(tmp_path)

    assert any("README.md" in problem for problem in problems), problems


def test_check_versions_reports_missing_source(tmp_path):
    _write_tree(tmp_path)
    (tmp_path / "AGENTS.md").unlink()

    problems = check_versions(tmp_path)

    assert any("AGENTS.md" in problem for problem in problems), problems


def test_sync_version_updates_every_source(tmp_path):
    _write_tree(tmp_path)

    changed = sync_version("0.2.0", tmp_path)

    assert "package.json" in changed
    assert "package-lock.json" in changed
    assert "backend/loglayer/__init__.py" in changed
    assert "README.md" in changed
    assert "AGENTS.md" in changed
    assert set(collect_versions(tmp_path).values()) == {"0.2.0"}
    assert check_versions(tmp_path) == []


def test_sync_version_keeps_nested_lockfile_versions(tmp_path):
    _write_tree(tmp_path)

    sync_version("0.2.0", tmp_path)

    lock = json.loads((tmp_path / "package-lock.json").read_text(encoding="utf-8"))
    assert lock["version"] == "0.2.0"
    assert lock["packages"][""]["version"] == "0.2.0"
    assert lock["packages"]["node_modules/demo"]["version"] == "0.1.4"


def test_sync_version_dry_run_does_not_write(tmp_path):
    _write_tree(tmp_path)
    before = (tmp_path / "package.json").read_text(encoding="utf-8")

    changed = sync_version("0.2.0", tmp_path, dry_run=True)

    assert changed
    assert (tmp_path / "package.json").read_text(encoding="utf-8") == before
    assert check_versions(tmp_path) == []


@pytest.mark.parametrize("version", ["0.2", "v0.2.0", "0.2.0-", "abc", ""])
def test_sync_version_rejects_invalid_version(tmp_path, version):
    _write_tree(tmp_path)

    with pytest.raises(ValueError):
        sync_version(version, tmp_path)


def test_cli_check_reports_mismatch(tmp_path, capsys):
    _write_tree(tmp_path)
    (tmp_path / "AGENTS.md").write_text(
        _render(AGENTS, "9.9.9"), encoding="utf-8"
    )

    assert main(["--check", "--root", str(tmp_path)]) == 1
    assert "版本不一致" in capsys.readouterr().out


def test_cli_version_dry_run_does_not_write(tmp_path, capsys):
    _write_tree(tmp_path)
    before = (tmp_path / "README.md").read_text(encoding="utf-8")

    assert main(["--version", "0.2.0", "--dry-run", "--root", str(tmp_path)]) == 0
    assert "将更新" in capsys.readouterr().out
    assert (tmp_path / "README.md").read_text(encoding="utf-8") == before


def test_cli_rejects_invalid_version(tmp_path, capsys):
    _write_tree(tmp_path)

    assert main(["--version", "bad", "--root", str(tmp_path)]) == 2
    assert "非法版本号" in capsys.readouterr().err
