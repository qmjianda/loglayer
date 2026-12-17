"""JSON Lines 支持的前端/文档契约测试（structured-json-logs）。"""

from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
README = REPO_ROOT / "README.md"
HELP_PANEL = REPO_ROOT / "frontend" / "src" / "components" / "HelpPanel.tsx"


def test_readme_describes_json_lines_support():
    text = README.read_text(encoding="utf-8")
    assert "JSON Lines" in text
    assert "JSON Lines 字段过滤" in text
    assert "JSON Lines 字段高亮" in text
    assert "jq -c" in text
    assert "jsonFieldPaths" not in text  # 面向用户文档，不写内部字段名
    # 明确限制：不做 JSONPath/倒排索引等非目标
    assert "JSONPath" in text or "非目标" in text


def test_help_panel_describes_json_lines_support():
    text = HELP_PANEL.read_text(encoding="utf-8")
    assert "JSON Lines" in text
    assert "JSON Lines 字段过滤" in text
    assert "JSON Lines 字段高亮" in text
    assert "字段" in text
