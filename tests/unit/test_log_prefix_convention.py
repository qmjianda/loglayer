"""后端日志 [Module] 前缀约定契约测试。"""

import ast
from pathlib import Path

BACKEND_PACKAGE = Path(__file__).resolve().parents[2] / "backend" / "loglayer"
EXCLUDED_FILES = {"cli.py"}
EXCLUDED_DIRS = {"assets", "__pycache__"}


def _first_literal(arg: ast.expr) -> str | None:
    if isinstance(arg, ast.Constant) and isinstance(arg.value, str):
        return arg.value
    if isinstance(arg, ast.JoinedStr):
        if not arg.values:
            return None
        first = arg.values[0]
        if isinstance(first, ast.Constant) and isinstance(first.value, str):
            return first.value
        return ""
    return None


def _collect_print_offenders() -> list[str]:
    offenders: list[str] = []
    for path in sorted(BACKEND_PACKAGE.rglob("*.py")):
        if any(part in EXCLUDED_DIRS for part in path.parts):
            continue
        if path.name in EXCLUDED_FILES:
            continue
        tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        lines = path.read_text(encoding="utf-8").splitlines()
        for node in ast.walk(tree):
            if not (
                isinstance(node, ast.Call)
                and isinstance(node.func, ast.Name)
                and node.func.id == "print"
            ):
                continue
            if not node.args:
                offenders.append(f"{path.name}:{node.lineno}: 裸 print()")
                continue
            literal = _first_literal(node.args[0])
            if literal is None:
                offenders.append(f"{path.name}:{node.lineno}: {lines[node.lineno - 1].strip()}")
            elif not literal.startswith("["):
                offenders.append(f"{path.name}:{node.lineno}: {literal[:60]!r}")
    return offenders


def test_backend_prints_use_module_prefix():
    offenders = _collect_print_offenders()
    assert offenders == [], "后端 print 输出缺少 [Module] 前缀:\n" + "\n".join(offenders)
