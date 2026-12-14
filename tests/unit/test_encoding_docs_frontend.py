"""P2 编码支持的前端/文档契约测试。"""

from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
README = REPO_ROOT / "README.md"
HELP_PANEL = REPO_ROOT / "frontend" / "src" / "components" / "HelpPanel.tsx"


def test_readme_describes_encoding_support():
    text = README.read_text(encoding="utf-8")
    assert "decodes text as UTF-8" not in text
    assert "Non-UTF-8 logs may contain replacement characters" not in text
    assert "当前读取/搜索链路按 UTF-8 解码" not in text
    assert "非 UTF-8 日志可能出现替换字符" not in text
    assert "GBK" in text
    assert "UTF-16" in text
    assert "encoding" in text.lower()


def test_help_panel_describes_encoding_support():
    text = HELP_PANEL.read_text(encoding="utf-8")
    assert "日志内容采用 UTF-8 解码" not in text
    assert "状态栏" in text
    assert "编码" in text
