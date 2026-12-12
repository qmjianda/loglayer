#!/usr/bin/env python3
"""构建平台专用 LogLayer wheel 并做安装/浏览器冒烟测试。

- Linux x86_64: `py3-none-manylinux_2_17_x86_64`，内置静态 musl rg（CentOS 7 兼容）。
- Windows x64: `py3-none-win_amd64`，内置 rg.exe。
- 不构建 sdist；源码安装请使用 GitHub 仓库。
"""

from __future__ import annotations

import argparse
import platform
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
NPM = "npm.cmd" if platform.system() == "Windows" else "npm"


def run(cmd: list[str], *, cwd: Path = ROOT) -> None:
    print(f"[build] $ {' '.join(cmd)}")
    subprocess.run(cmd, cwd=str(cwd), check=True)


def host_platform() -> str:
    system = platform.system()
    if system == "Linux":
        return "linux"
    if system == "Windows":
        return "windows"
    raise SystemExit(
        f"[build] unsupported build host: {system} {platform.machine()}; "
        "supported: Linux x86_64, Windows x64"
    )


def platform_tag(platform_name: str) -> str:
    if platform_name == "linux":
        machine = platform.machine().lower()
        if machine not in ("x86_64", "amd64"):
            raise SystemExit(f"[build] only Linux x86_64 is supported, got {machine}")
        return "manylinux_2_17_x86_64"
    if platform_name == "windows":
        machine = platform.machine().lower()
        if machine not in ("amd64", "x86_64"):
            raise SystemExit(f"[build] only Windows x64 is supported, got {machine}")
        return "win_amd64"
    raise SystemExit(f"[build] unsupported platform: {platform_name}")


def prepare_frontend(clean_install: bool) -> None:
    if clean_install or not (ROOT / "node_modules").is_dir():
        run([NPM, "ci"])
    run([NPM, "run", "build"])
    if not (FRONTEND_DIST / "index.html").is_file():
        raise SystemExit("[build] frontend build missing dist/index.html")


def copy_rg_assets(platform_name: str) -> None:
    exe = "rg.exe" if platform_name == "windows" else "rg"
    binary = BIN_DIR / platform_name / exe
    if not binary.is_file():
        raise SystemExit(f"[build] missing ripgrep binary: {binary}")
    target = ASSETS / "bin" / platform_name
    target.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, target / exe)

    license_root = ASSETS / "licenses" / "ripgrep" / platform_name
    for source in sorted((BIN_DIR / platform_name).glob("ripgrep-*")):
        if not source.is_dir():
            continue
        license_root.mkdir(parents=True, exist_ok=True)
        for name in ("COPYING", "LICENSE-MIT", "UNLICENSE"):
            license_file = source / name
            if license_file.is_file():
                shutil.copy2(license_file, license_root / name)
    (ASSETS / "licenses").mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / "LICENSE", ASSETS / "licenses" / "LICENSE")


def prepare_assets(platform_name: str) -> None:
    if ASSETS.exists():
        shutil.rmtree(ASSETS)
    ASSETS.mkdir(parents=True)
    shutil.copytree(FRONTEND_DIST, ASSETS / "www")
    copy_rg_assets(platform_name)


def build_wheel(platform_name: str) -> Path:
    if RELEASE_DIR.exists():
        shutil.rmtree(RELEASE_DIR)
    RELEASE_DIR.mkdir(parents=True)
    try:
        import build  # noqa: F401
    except ImportError:
        raise SystemExit(
            '[build] missing "build"; install dev deps: pip install -e ".[dev]"'
        )
    run(
        [
            sys.executable,
            "-m",
            "build",
            "--wheel",
            "--outdir",
            str(RELEASE_DIR),
        ]
    )
    wheel = next(RELEASE_DIR.glob("loglayer-*.whl"), None)
    if wheel is None:
        raise SystemExit("[build] no wheel produced")

    target_tag = platform_tag(platform_name)
    if platform_name == "linux":
        run(
            [
                sys.executable,
                "-m",
                "wheel",
                "tags",
                "--platform-tag",
                target_tag,
                "--remove",
                str(wheel),
            ]
        )
        wheel = next(RELEASE_DIR.glob(f"loglayer-*-{target_tag}.whl"), None)
        if wheel is None:
            raise SystemExit("[build] failed to retag wheel as manylinux")
    elif target_tag not in wheel.name:
        raise SystemExit(f"[build] expected {target_tag} wheel, got {wheel.name}")

    run([sys.executable, "-m", "twine", "check", str(wheel)])
    return wheel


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
    """用真实浏览器加载生产包，捕获黑屏/运行时异常。"""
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


def smoke_test(wheel: Path) -> None:
    smoke_root = Path(tempfile.mkdtemp(prefix="loglayer-smoke-"))
    venv_dir = smoke_root / "venv"
    venv.EnvBuilder(with_pip=True, system_site_packages=True).create(venv_dir)
    python = venv_dir / ("Scripts/python.exe" if platform.system() == "Windows" else "bin/python")
    script = venv_dir / ("Scripts/loglayer.exe" if platform.system() == "Windows" else "bin/loglayer")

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
    parser = argparse.ArgumentParser(description="Build a platform-specific LogLayer wheel")
    parser.add_argument(
        "--platform",
        choices=["auto", "linux", "windows"],
        default="auto",
        help="target platform; auto detects the current OS",
    )
    parser.add_argument("--clean-install", action="store_true", help="force npm ci")
    parser.add_argument("--skip-frontend", action="store_true")
    parser.add_argument("--skip-smoke", action="store_true")
    args = parser.parse_args()

    platform_name = host_platform() if args.platform == "auto" else args.platform
    if platform_name != host_platform():
        raise SystemExit(
            f"[build] cannot build {platform_name} wheel on {host_platform()}; "
            "run the build on the target OS"
        )

    print(f"[build] platform={platform_name} tag={platform_tag(platform_name)}")
    if not args.skip_frontend:
        prepare_frontend(args.clean_install)
    prepare_assets(platform_name)
    wheel = build_wheel(platform_name)
    if not args.skip_smoke:
        smoke_test(wheel)

    print("[build] artifacts:")
    for artifact in sorted(RELEASE_DIR.iterdir()):
        print(f"  {artifact} ({artifact.stat().st_size / 1024 / 1024:.1f} MiB)")


if __name__ == "__main__":
    main()
