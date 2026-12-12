#!/usr/bin/env python3
"""构建 LogLayer 发布产物（wheel/sdist）并做安装冒烟测试。

替代旧 PyInstaller 打包：PyPI 为主通道，Docker 从同一份源码安装。
"""

from __future__ import annotations

import argparse
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
import venv
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKEND = ROOT / "backend"
ASSETS = BACKEND / "loglayer" / "assets"
FRONTEND_DIST = ROOT / "dist"
RELEASE_DIR = ROOT / "dist_release"
BIN_DIR = ROOT / "bin"


def run(cmd: list[str], *, cwd: Path = ROOT) -> None:
    print(f"[build] $ {' '.join(cmd)}")
    subprocess.run(cmd, cwd=str(cwd), check=True)


def prepare_frontend(clean_install: bool) -> None:
    if clean_install or not (ROOT / "node_modules").is_dir():
        run(["npm", "ci"])
    run(["npm", "run", "build"])
    if not (FRONTEND_DIST / "index.html").is_file():
        raise SystemExit("[build] frontend build missing dist/index.html")


def copy_rg_licenses() -> None:
    license_root = ASSETS / "licenses" / "ripgrep"
    license_root.parent.mkdir(parents=True, exist_ok=True)
    for platform_name, exe in (("linux", "rg"), ("windows", "rg.exe")):
        binary = BIN_DIR / platform_name / exe
        if not binary.is_file():
            raise SystemExit(f"[build] missing ripgrep binary: {binary}")
        target = ASSETS / "bin" / platform_name
        target.mkdir(parents=True, exist_ok=True)
        shutil.copy2(binary, target / exe)
        # 复制该平台 ripgrep 发行目录内的许可文件
        for source in sorted((BIN_DIR / platform_name).glob("ripgrep-*")):
            if not source.is_dir():
                continue
            dest = license_root / platform_name
            dest.mkdir(parents=True, exist_ok=True)
            for name in ("COPYING", "LICENSE-MIT", "UNLICENSE"):
                license_file = source / name
                if license_file.is_file():
                    shutil.copy2(license_file, dest / name)
    shutil.copy2(ROOT / "LICENSE", ASSETS / "licenses" / "LICENSE")


def prepare_assets() -> None:
    if ASSETS.exists():
        shutil.rmtree(ASSETS)
    ASSETS.mkdir(parents=True)
    shutil.copytree(FRONTEND_DIST, ASSETS / "www")
    copy_rg_licenses()


def build_distributions() -> None:
    if RELEASE_DIR.exists():
        shutil.rmtree(RELEASE_DIR)
    RELEASE_DIR.mkdir(parents=True)
    try:
        import build  # noqa: F401
    except ImportError:
        raise SystemExit(
            '[build] missing "build"; install dev deps: pip install -e ".[dev]"'
        )
    run([sys.executable, "-m", "build", "--outdir", str(RELEASE_DIR)])
    artifacts = sorted(str(path) for path in RELEASE_DIR.iterdir())
    try:
        run([sys.executable, "-m", "twine", "check", *artifacts])
    except subprocess.CalledProcessError:
        raise SystemExit('[build] twine check failed; install dev deps: pip install -e ".[dev]"')


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def wait_for_server(port: int, timeout: float = 20.0) -> bool:
    deadline = time.time() + timeout
    url = f"http://127.0.0.1:{port}/api/version"
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(url, timeout=0.5) as response:
                if response.status == 200:
                    return True
        except Exception:
            time.sleep(0.2)
    return False


def browser_smoke(url: str) -> None:
    """用真实浏览器加载生产包，捕获黑屏/运行时异常（如 chunk 循环依赖）。"""
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        print("[smoke] playwright not installed; skip browser smoke")
        return

    errors: list[str] = []
    with sync_playwright() as p:
        try:
            browser = p.chromium.launch(headless=True)
        except Exception as exc:
            print(f"[smoke] chromium unavailable; skip browser smoke: {exc}")
            return
        page = browser.new_page()
        page.on("pageerror", lambda exc: errors.append(f"pageerror: {exc}"))
        page.on(
            "console",
            lambda msg: errors.append(f"console[{msg.type}]: {msg.text}")
            if msg.type == "error"
            else None,
        )
        try:
            page.goto(url, wait_until="networkidle", timeout=30000)
            page.wait_for_selector('button:has-text("浏览并打开")', timeout=15000)
        except Exception as exc:
            errors.append(f"load failed: {exc}")
        finally:
            browser.close()
    if errors:
        raise SystemExit("[smoke] browser errors:\n" + "\n".join(errors[:10]))
    print("[smoke] browser OK")


def smoke_test() -> None:
    wheel = next(RELEASE_DIR.glob("loglayer-*.whl"), None)
    if wheel is None:
        raise SystemExit("[build] no wheel produced")
    smoke_root = Path(tempfile.mkdtemp(prefix="loglayer-smoke-"))
    venv_dir = smoke_root / "venv"
    venv.EnvBuilder(with_pip=True, system_site_packages=True).create(venv_dir)
    python = venv_dir / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    script = venv_dir / ("Scripts/loglayer.exe" if os.name == "nt" else "bin/loglayer")

    run([str(python), "-m", "pip", "install", "--no-deps", str(wheel)])
    version = subprocess.run(
        [str(script), "--version"], capture_output=True, text=True, check=True
    ).stdout.strip()
    print(f"[smoke] {version}")

    port = pick_free_port()
    process = subprocess.Popen(
        [str(script), "--no-browser", "--port", str(port)],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        if not wait_for_server(port):
            output = process.stdout.read() if process.stdout else ""
            raise SystemExit(f"[smoke] server failed to start\n{output}")
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5) as response:
            html = response.read().decode("utf-8", errors="replace")
        if "LogLayer" not in html:
            raise SystemExit("[smoke] index.html does not look like LogLayer")
        browser_smoke(f"http://127.0.0.1:{port}/")
        print(f"[smoke] wheel OK: {wheel.name}")
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
        shutil.rmtree(smoke_root, ignore_errors=True)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build LogLayer wheel/sdist")
    parser.add_argument(
        "--clean-install", action="store_true", help="force npm ci before build"
    )
    parser.add_argument("--skip-frontend", action="store_true")
    parser.add_argument("--skip-smoke", action="store_true")
    args = parser.parse_args()

    if not args.skip_frontend:
        prepare_frontend(args.clean_install)
    prepare_assets()
    build_distributions()
    if not args.skip_smoke:
        smoke_test()

    print("[build] artifacts:")
    for artifact in sorted(RELEASE_DIR.iterdir()):
        print(f"  {artifact} ({artifact.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
