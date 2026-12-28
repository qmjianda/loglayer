#!/usr/bin/env python3
"""同步与校验 LogLayer 的版本号来源。

用法：
    python tools/release.py --check
    python tools/release.py --version 0.2.0 --dry-run
    python tools/release.py --version 0.2.0

只处理版本号与 README badge；CHANGELOG 仍由 git-cliff 生成，tag 与发布由人工执行。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from typing import Callable, Iterable

ROOT = Path(__file__).resolve().parents[1]
VERSION_PATTERN = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$")

Source = tuple[str, str, Callable[[str], str | None]]


def _package_version(text: str) -> str | None:
    match = re.search(r'(?m)^  "version":\s*"([^"]+)"', text)
    return match.group(1) if match else None


def _cargo_workspace_version(text: str) -> str | None:
    section = re.search(r"(?ms)^\[workspace\.package\]\s*$(.*?)(?=^\[|\Z)", text)
    if not section:
        return None
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', section.group(1))
    return match.group(1) if match else None


def _cargo_lock_version(text: str) -> str | None:
    versions = set()
    for name in ("loglayer-core", "loglayer-local", "loglayer-protocol"):
        match = re.search(
            rf'(?ms)^name = "{re.escape(name)}"\nversion = "([^"]+)"', text
        )
        if not match:
            return None
        versions.add(match.group(1))
    return versions.pop() if len(versions) == 1 else None


def _readme_version(text: str) -> str | None:
    badge = re.search(r"badge/version-(.+?)-blue", text)
    alt = re.search(r'alt="Version ([^"]+)"', text)
    if not badge or not alt:
        return None
    if badge.group(1) != alt.group(1):
        raise ValueError("README badge 与 alt 文本版本不一致")
    return badge.group(1)


def _agents_version(text: str) -> str | None:
    match = re.search(r"（当前 ([^）]+)）", text)
    return match.group(1) if match else None


def _python_package_version(text: str) -> str | None:
    match = re.search(r'(?m)^__version__\s*=\s*"([^"]+)"', text)
    return match.group(1) if match else None


SOURCES: tuple[Source, ...] = (
    ("package.json", "package.json", _package_version),
    ("package-lock.json", "package-lock.json", _package_version),
    ("Cargo.toml", "Cargo.toml", _cargo_workspace_version),
    ("Cargo.lock", "Cargo.lock", _cargo_lock_version),
    ("README.md", "README.md", _readme_version),
    ("AGENTS.md", "AGENTS.md", _agents_version),
    ("python/loglayer/__init__.py", "python/loglayer/__init__.py", _python_package_version),
)


def collect_versions(root: Path = ROOT) -> dict[str, str]:
    """读取全部来源的版本号；缺失或无法解析时抛出异常。"""
    versions: dict[str, str] = {}
    for label, relative, extractor in SOURCES:
        path = root / relative
        text = path.read_text(encoding="utf-8")
        version = extractor(text)
        if not version:
            raise ValueError(f"{label} 中未找到版本号")
        versions[label] = version
    return versions


def check_versions(root: Path = ROOT) -> list[str]:
    """返回版本来源的问题列表；全部一致时返回空列表。"""
    problems: list[str] = []
    versions: dict[str, str] = {}
    for label, relative, extractor in SOURCES:
        path = root / relative
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as error:
            problems.append(f"无法读取 {label}: {error}")
            continue
        try:
            version = extractor(text)
        except ValueError as error:
            problems.append(f"{label}: {error}")
            continue
        if not version:
            problems.append(f"{label} 中未找到版本号")
            continue
        versions[label] = version
    if len(set(versions.values())) > 1:
        detail = ", ".join(f"{label}={version}" for label, version in versions.items())
        problems.append(f"版本不一致: {detail}")
    return problems


def _replace_package_version(text: str, version: str) -> str:
    return re.sub(
        r'(?m)^(  "version":\s*")[^"]+(")',
        rf"\g<1>{version}\g<2>",
        text,
        count=1,
    )


def _replace_lockfile_version(text: str, version: str) -> str:
    text = _replace_package_version(text, version)
    return re.sub(
        r'(?m)^(    "": \{\n      "name": "[^"]+",\n      "version": ")[^"]+(")',
        rf"\g<1>{version}\g<2>",
        text,
        count=1,
    )


def _replace_cargo_workspace_version(text: str, version: str) -> str:
    return re.sub(
        r'(?ms)(^\[workspace\.package\][^\[]*?^version\s*=\s*")[^"]+(")',
        rf"\g<1>{version}\g<2>",
        text,
        count=1,
    )


def _replace_cargo_lock_version(text: str, version: str) -> str:
    for name in ("loglayer-core", "loglayer-local", "loglayer-protocol"):
        text = re.sub(
            rf'(?ms)(^name = "{re.escape(name)}"\nversion = ")[^"]+(")',
            rf"\g<1>{version}\g<2>",
            text,
            count=1,
        )
    return text


def _replace_readme_version(text: str, version: str) -> str:
    text = re.sub(r"badge/version-.+?-blue", f"badge/version-{version}-blue", text)
    return re.sub(r'alt="Version [^"]+"', f'alt="Version {version}"', text)


def _replace_agents_version(text: str, version: str) -> str:
    return re.sub(r"（当前 [^）]+）", f"（当前 {version}）", text, count=1)


def _replace_python_package_version(text: str, version: str) -> str:
    return re.sub(
        r'(?m)^(__version__\s*=\s*")[^"]+(")', rf"\g<1>{version}\g<2>", text, count=1
    )


UPDATERS: tuple[tuple[str, Callable[[str, str], str]], ...] = (
    ("package.json", _replace_package_version),
    ("package-lock.json", _replace_lockfile_version),
    ("Cargo.toml", _replace_cargo_workspace_version),
    ("Cargo.lock", _replace_cargo_lock_version),
    ("README.md", _replace_readme_version),
    ("AGENTS.md", _replace_agents_version),
    ("python/loglayer/__init__.py", _replace_python_package_version),
)


def sync_version(
    version: str,
    root: Path = ROOT,
    dry_run: bool = False,
) -> list[str]:
    """把全部来源同步到指定版本，返回发生变化的文件列表。"""
    if not VERSION_PATTERN.match(version):
        raise ValueError(f"非法版本号: {version!r}，应形如 0.2.0 或 0.2.0-rc.1")

    changed: list[str] = []
    for relative, updater in UPDATERS:
        path = root / relative
        text = path.read_text(encoding="utf-8")
        updated = updater(text, version)
        if updated == text:
            continue
        if not dry_run:
            path.write_text(updated, encoding="utf-8")
        changed.append(relative)
    return changed


def _print_lines(lines: Iterable[str]) -> None:
    for line in lines:
        print(line)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="校验或同步 LogLayer 版本号")
    parser.add_argument("--check", action="store_true", help="只校验版本来源是否一致")
    parser.add_argument("--version", help="要写入的版本号，如 0.2.0")
    parser.add_argument("--dry-run", action="store_true", help="只打印将变更的文件")
    parser.add_argument("--root", type=Path, default=ROOT, help="仓库根目录")
    args = parser.parse_args(argv)

    if args.check:
        problems = check_versions(args.root)
        if problems:
            _print_lines(problems)
            return 1
        version = collect_versions(args.root)["package.json"]
        print(f"版本一致: {version}")
        return 0

    if not args.version:
        parser.error("需要 --check 或 --version")

    try:
        changed = sync_version(args.version, args.root, dry_run=args.dry_run)
    except ValueError as error:
        print(f"[Release] {error}", file=sys.stderr)
        return 2

    if not changed:
        print(f"版本已是 {args.version}，无需修改")
        return 0

    action = "将更新" if args.dry_run else "已更新"
    print(f"{action}: {', '.join(changed)}")
    if not args.dry_run:
        problems = check_versions(args.root)
        if problems:
            _print_lines(problems)
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
