#!/bin/bash
# 在 manylinux2014（glibc 2.17）容器中验证平台 wheel、静态 rg 与启动流程。
set -euo pipefail

PY=/opt/python/cp310-cp310/bin/python
$PY -m pip install --upgrade pip >/dev/null
$PY -m pip install /dist/loglayer-*.whl
$PY -m loglayer.cli --version

$PY - <<'PY'
import socket
import subprocess
import sys
import time
import urllib.request

from loglayer.paths import bin_candidates
from loglayer.bridge.utils import find_rg_binary

rg = find_rg_binary(bin_candidates())
print(f"[manylinux] rg={rg}")
if not rg:
    raise SystemExit("bundled ripgrep not found")
subprocess.run([rg, "--version"], check=True)

with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]

proc = subprocess.Popen(
    [sys.executable, "-m", "loglayer.cli", "--no-browser", "--port", str(port)]
)
try:
    for _ in range(100):
        try:
            with urllib.request.urlopen(
                f"http://127.0.0.1:{port}/api/version", timeout=1
            ) as response:
                print(f"[manylinux] api={response.read().decode()}")
                break
        except Exception:
            time.sleep(0.2)
    else:
        raise SystemExit("LogLayer server did not become ready")
finally:
    proc.terminate()
    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
PY
