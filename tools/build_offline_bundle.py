#!/usr/bin/env python3
"""构建 CentOS 7（glibc 2.17）离线包。

包含：
- 固定版本的 python-build-standalone 运行时（x86_64-unknown-linux-gnu）
- loglayer manylinux_2_17 wheel + 全部依赖 wheelhouse
- 已安装到 app/site-packages 的运行目录
- start.sh / README / SHA256SUMS

构建机需要联网下载 Python 与依赖；产物本身完全离线。
"""

from __future__ import annotations

import argparse
import hashlib
import os
import platform
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RELEASE_DIR = ROOT / "dist_release"
OUT_DIR = ROOT / "dist_offline"
# WSL 的 /mnt/d 对 symlink 不可靠；运行时/打包 staging 放到系统临时目录（ext4）。
STAGING_DIR = Path(tempfile.gettempdir()) / "loglayer-offline-build"
CACHE_DIR = Path(tempfile.gettempdir()) / "loglayer-offline-cache"

PYTHON_RELEASE = "20261211"
PYTHON_VERSION = "3.12.16"
PYTHON_ASSET = (
    f"cpython-{PYTHON_VERSION}+{PYTHON_RELEASE}-"
    "x86_64-unknown-linux-gnu-install_only.tar.gz"
)
PYTHON_URL = (
    "https://github.com/astral-sh/python-build-standalone/releases/download/"
    f"{PYTHON_RELEASE}/cpython-{PYTHON_VERSION}%2B{PYTHON_RELEASE}-"
    "x86_64-unknown-linux-gnu-install_only.tar.gz"
)
PYTHON_SHA256 = "cd959f38722c05b785b263c2514ef9fae32ee0f216de415986e673d6af73dda7"


def run(cmd: list[str], *, cwd: Path = ROOT) -> None:
    print(f"[offline] $ {' '.join(cmd)}")
    subprocess.run(cmd, cwd=str(cwd), check=True)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def download(url: str, target: Path, expected_sha256: str | None = None) -> Path:
    if target.is_file():
        if expected_sha256 is None or sha256(target) == expected_sha256:
            print(f"[offline] cached {target}")
            return target
        target.unlink()
    target.parent.mkdir(parents=True, exist_ok=True)
    print(f"[offline] downloading {url}")
    urllib.request.urlretrieve(url, target)
    actual = sha256(target)
    if expected_sha256 and actual != expected_sha256:
        target.unlink(missing_ok=True)
        raise SystemExit(
            f"[offline] checksum mismatch for {target.name}: {actual} != {expected_sha256}"
        )
    return target


def find_wheel(explicit: str | None) -> Path:
    if explicit:
        wheel = Path(explicit)
        if not wheel.is_file():
            raise SystemExit(f"[offline] wheel not found: {wheel}")
        return wheel
    wheels = sorted(RELEASE_DIR.glob("loglayer-*-manylinux_2_17_x86_64.whl"))
    if not wheels:
        raise SystemExit(
            "[offline] no manylinux_2_17 wheel; run tools/build_release.py first"
        )
    return wheels[-1]


def prepare_python(bundle: Path) -> Path:
    archive = download(
        PYTHON_URL, CACHE_DIR / PYTHON_ASSET, expected_sha256=PYTHON_SHA256
    )
    python_dir = CACHE_DIR / f"python-{PYTHON_VERSION}"
    if not python_dir.is_dir():
        extract_dir = CACHE_DIR / f"extract-{PYTHON_VERSION}"
        if extract_dir.exists():
            shutil.rmtree(extract_dir)
        extract_dir.mkdir(parents=True)
        with tarfile.open(archive, "r:gz") as tar:
            tar.extractall(extract_dir)
        source = extract_dir / "python"
        if not source.is_dir():
            raise SystemExit("[offline] python-build-standalone archive layout changed")
        shutil.copytree(source, python_dir, symlinks=True)
        shutil.rmtree(extract_dir)
    shutil.copytree(python_dir, bundle / "python", symlinks=True)
    python = bundle / "python" / "bin" / f"python{PYTHON_VERSION.rsplit('.', 1)[0]}"
    if not python.is_file():
        candidates = sorted((bundle / "python" / "bin").glob("python3*"))
        if not candidates:
            raise SystemExit("[offline] bundled python executable not found")
        python = candidates[0]
    return python


def download_wheels(bundle: Path, wheel: Path) -> None:
    wheelhouse = bundle / "wheelhouse"
    wheelhouse.mkdir(parents=True)
    shutil.copy2(wheel, wheelhouse / wheel.name)
    run(
        [
            sys.executable,
            "-m",
            "pip",
            "download",
            "--only-binary=:all:",
            "--platform",
            "manylinux_2_17_x86_64",
            "--python-version",
            "312",
            "--implementation",
            "cp",
            "--abi",
            "cp312",
            "--dest",
            str(wheelhouse),
            "--find-links",
            str(RELEASE_DIR),
            f"loglayer=={wheel.stem.split('-')[1]}",
        ]
    )
    # 如果 pip 下载了 PyPI 同版本 wheel，以本地构建产物为准
    for candidate in wheelhouse.glob("loglayer-*.whl"):
        if candidate.name != wheel.name:
            candidate.unlink()


def install_app(bundle: Path, python: Path, version: str) -> None:
    site_packages = bundle / "app" / "site-packages"
    site_packages.mkdir(parents=True)
    run(
        [
            str(python),
            "-m",
            "pip",
            "install",
            "--no-index",
            "--find-links",
            str(bundle / "wheelhouse"),
            "--target",
            str(site_packages),
            f"loglayer=={version}",
        ]
    )
    rg = site_packages / "loglayer" / "assets" / "bin" / "linux" / "rg"
    if not rg.is_file():
        raise SystemExit("[offline] bundled loglayer wheel missing static rg")
    if not os.access(rg, os.X_OK):
        rg.chmod(rg.stat().st_mode | 0o111)


def write_files(bundle: Path, python: Path, version: str) -> None:
    python_rel = python.relative_to(bundle)
    start = bundle / "start.sh"
    start.write_text(
        "#!/bin/sh\n"
        'DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)\n'
        'export PYTHONPATH="$DIR/app/site-packages"\n'
        f'exec "$DIR/{python_rel.as_posix()}" -m loglayer.cli "$@"\n',
        encoding="utf-8",
    )
    start.chmod(0o755)
    (bundle / "README.txt").write_text(
        f"""LogLayer {version} - CentOS 7 / Linux x86_64 offline bundle

Usage:
  ./start.sh                 # start and open the browser
  ./start.sh --no-browser    # server mode; open http://127.0.0.1:12345 manually
  ./start.sh --port 12346

Requires: CentOS 7 x86_64 or any glibc >= 2.17 Linux.
Python, ripgrep and all Python dependencies are bundled.

Verify the archive before deployment:
  sha256sum -c LogLayer-<version>-centos7-x86_64-offline.tar.gz.sha256
""",
        encoding="utf-8",
    )
    sums = []
    for path in sorted(bundle.rglob("*")):
        if path.is_symlink() or not path.is_file():
            continue
        if path != bundle / "SHA256SUMS":
            sums.append(f"{sha256(path)}  {path.relative_to(bundle).as_posix()}")
    (bundle / "SHA256SUMS").write_text("\n".join(sums) + "\n", encoding="utf-8")


def smoke_test(bundle: Path, python: Path) -> None:
    rg = bundle / "app" / "site-packages" / "loglayer" / "assets" / "bin" / "linux" / "rg"
    subprocess.run([str(rg), "--version"], check=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    process = subprocess.Popen(
        [str(bundle / "start.sh"), "--no-browser", "--port", str(port)]
    )
    try:
        for _ in range(100):
            try:
                with urllib.request.urlopen(
                    f"http://127.0.0.1:{port}/api/version", timeout=1
                ) as response:
                    print(f"[offline] api={response.read().decode()}")
                    break
            except Exception:
                time.sleep(0.2)
        else:
            raise SystemExit("[offline] server did not become ready")
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()


def make_archive(bundle: Path, version: str) -> Path:
    archive = OUT_DIR / f"LogLayer-{version}-centos7-x86_64-offline.tar.gz"
    if archive.exists():
        archive.unlink()
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(bundle, arcname=bundle.name, recursive=True)
    checksum = OUT_DIR / f"{archive.name}.sha256"
    checksum.write_text(f"{sha256(archive)}  {archive.name}\n", encoding="utf-8")
    return archive


def main() -> None:
    parser = argparse.ArgumentParser(description="Build CentOS 7 offline bundle")
    parser.add_argument("--wheel", help="path to loglayer manylinux_2_17 wheel")
    parser.add_argument("--version", default=None)
    parser.add_argument("--skip-smoke", action="store_true")
    args = parser.parse_args()

    if platform.system() != "Linux" or platform.machine().lower() not in (
        "x86_64",
        "amd64",
    ):
        raise SystemExit("[offline] build on Linux x86_64")

    wheel = find_wheel(args.wheel)
    version = args.version or wheel.stem.split("-")[1]
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    STAGING_DIR.mkdir(parents=True, exist_ok=True)
    bundle = STAGING_DIR / f"LogLayer-{version}-centos7-x86_64"
    if bundle.exists():
        shutil.rmtree(bundle)
    bundle.mkdir(parents=True)

    python = prepare_python(bundle)
    print(f"[offline] python={python}")
    download_wheels(bundle, wheel)
    install_app(bundle, python, version)
    write_files(bundle, python, version)
    if not args.skip_smoke:
        smoke_test(bundle, python)
    archive = make_archive(bundle, version)
    print(f"[offline] bundle: {archive} ({archive.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
