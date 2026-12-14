"""公开文档与实现行为的契约测试，防止 README/AGENTS 再次漂移。"""

from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
README = REPO_ROOT / "README.md"
AGENTS = REPO_ROOT / "AGENTS.md"


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def test_readme_runtime_requirement_matches_toolchain():
    content = _read(README)
    assert "Node.js 18+" not in content
    assert "Node.js 22.12+" in content


def test_readme_file_watch_description_is_current():
    content = _read(README)
    assert "does not automatically re-index" not in content.lower()
    assert "incrementally indexes appended content" in content
    assert "1.2 seconds" in content
    assert "追加内容会增量索引" in content
    assert "每 1.2 秒" in content


def test_readme_does_not_claim_full_line_loading():
    assert "完整加载所有行" not in _read(README)


def test_agents_memory_limit_describes_offset_index():
    content = _read(AGENTS)
    assert "完整加载所有行" not in content
    assert "常驻行偏移索引" in content
