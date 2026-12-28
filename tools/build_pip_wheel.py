#!/usr/bin/env python3
"""构建内置原生二进制的平台专用 LogLayer wheel。

- Linux x86_64: 内置静态 musl 构建的 `loglayer`，标记 `py3-none-manylinux_2_17_x86_64`
- Windows x64: 内置 `loglayer.exe`，标记 `py3-none-win_amd64`
- 不构建 sdist；源码安装请使用 GitHub 仓库。
"""

from __future__ import annotations

import argparse
import platform
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PYTHON_PACKAGE = ROOT / "python" / "loglayer"
PYPROJECT = ROOT / "pyproject.toml"
README = ROOT / "README.md"
LICENSE = ROOT / "LICENSE"
RELEASE_DIR = ROOT / "dist_pypi"

PLATFORM_SPECS: dict[str, dict[str, str]] = {
    "linux": {"asset": "loglayer", "tag": "manylinux_2_17_x86_64"},
    "windows": {"asset": "loglayer.exe", "tag": "win_amd64"},
}


def host_platform() -> str:
    system = platform.system()
    if system == "Linux":
        return "linux"
    if system == "Windows":
        return "windows"
    raise SystemExit(f"[pypi] 不支持的构建平台: {system}")


def package_version() -> str:
    init_text = (PYTHON_PACKAGE / "__init__.py").read_text(encoding="utf-8")
    match = re.search(r'(?m)^__version__\s*=\s*"([^"]+)"', init_text)
    if not match:
        raise SystemExit("[pypi] 无法从 python/loglayer/__init__.py 解析版本号")
    return match.group(1)


def default_binary(platform_name: str) -> Path:
    if platform_name == "windows":
        candidate = ROOT / "target" / "release" / "loglayer.exe"
    else:
        musl = ROOT / "target" / "x86_64-unknown-linux-musl" / "release" / "loglayer"
        candidate = musl if musl.is_file() else ROOT / "target" / "release" / "loglayer"
    return candidate


def run(cmd: list[str], *, cwd: Path = ROOT) -> None:
    print(f"[pypi] $ {' '.join(cmd)}")
    subprocess.run(cmd, cwd=str(cwd), check=True)


def stage_sources(staging: Path, platform_name: str, binary: Path) -> None:
    shutil.copy2(PYPROJECT, staging / "pyproject.toml")
    shutil.copy2(README, staging / "README.md")
    shutil.copy2(LICENSE, staging / "LICENSE")
    target_package = staging / "python" / "loglayer"
    target_package.mkdir(parents=True)
    for source in sorted(PYTHON_PACKAGE.glob("*.py")):
        shutil.copy2(source, target_package / source.name)
    bin_dir = target_package / "_bin"
    bin_dir.mkdir()
    (bin_dir / "__init__.py").write_text("", encoding="utf-8")
    staged_binary = bin_dir / PLATFORM_SPECS[platform_name]["asset"]
    shutil.copy2(binary, staged_binary)
    if platform_name == "linux":
        staged_binary.chmod(0o755)


def build_wheel(platform_name: str, binary: Path, outdir: Path) -> Path:
    spec = PLATFORM_SPECS[platform_name]
    if not binary.is_file():
        raise SystemExit(f"[pypi] 原生二进制不存在: {binary}")
    outdir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="loglayer-pypi-") as raw:
        staging = Path(raw) / "src"
        staging.mkdir()
        stage_sources(staging, platform_name, binary)
        built_dir = Path(raw) / "built"
        run(
            [
                sys.executable,
                "-m",
                "build",
                "--wheel",
                "--no-isolation",
                "--outdir",
                str(built_dir),
                str(staging),
            ]
        )
        wheel = next(built_dir.glob("loglayer-*.whl"), None)
        if wheel is None:
            raise SystemExit("[pypi] 未生成 wheel")
        # 纯 Python 包默认标记 py3-none-any；改为真实平台标签，避免不支持平台安装后无法运行。
        run(
            [
                sys.executable,
                "-m",
                "wheel",
                "tags",
                "--platform-tag",
                spec["tag"],
                "--remove",
                str(wheel),
            ]
        )
        retagged = next(built_dir.glob(f"loglayer-*-{spec['tag']}.whl"), None)
        if retagged is None:
            raise SystemExit(f"[pypi] 未能生成 {spec['tag']} 平台 wheel")
        final = outdir / retagged.name
        if final.exists():
            final.unlink()
        shutil.copy2(retagged, final)
        print(f"[pypi] built {final}")
        return final


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="构建 LogLayer 平台 wheel")
    parser.add_argument("--platform", choices=sorted(PLATFORM_SPECS), default=None)
    parser.add_argument("--binary", type=Path, default=None, help="原生可执行文件路径")
    parser.add_argument("--outdir", type=Path, default=RELEASE_DIR)
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    platform_name = args.platform or host_platform()
    binary = args.binary if args.binary is not None else default_binary(platform_name)
    version = package_version()
    print(f"[pypi] building loglayer {version} wheel for {platform_name}")
    build_wheel(platform_name, binary, args.outdir)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
