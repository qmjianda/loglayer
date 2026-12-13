"""e2e 平台预检验收测试。

对应 OpenSpec 变更 harden-e2e-platform-preflight 中 e2e-env-check 的场景：
- 跨平台 backend 占用 12345 时阻止运行；
- 同平台或探测失败时不误判。
"""

from __future__ import annotations

import json
import os
import platform
import socket
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
PLATFORM_SCRIPT = REPO_ROOT / "scripts" / "check_e2e_platform.py"
ENV_CHECK_SCRIPT = REPO_ROOT / "scripts" / "e2e-env-check.sh"


class _PlatformHandler(BaseHTTPRequestHandler):
    platform_name = "Windows"
    body_override: bytes | None = None

    def do_GET(self):  # noqa: N802 - pytest 不关心命名
        if self.path != "/api/platform":
            self.send_error(404)
            return
        body = self.body_override
        if body is None:
            body = json.dumps(self.platform_name).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format, *args):  # noqa: A002 - 标准库签名
        return


def _serve_platform(name: str | None = None, body: bytes | None = None):
    handler = type(
        "Handler",
        (_PlatformHandler,),
        {"platform_name": name or "Windows", "body_override": body},
    )
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, thread


def _stop_server(server: ThreadingHTTPServer, thread: threading.Thread) -> None:
    server.shutdown()
    server.server_close()
    thread.join(timeout=2)


def _run_platform_script(port: int) -> subprocess.CompletedProcess:
    return subprocess.run(
        [sys.executable, str(PLATFORM_SCRIPT), "--port", str(port)],
        capture_output=True,
        text=True,
        timeout=10,
    )


def test_cross_platform_backend_exits_3():
    local = platform.system()
    remote = "Windows" if local != "Windows" else "Linux"
    server, thread = _serve_platform(remote)
    try:
        result = _run_platform_script(server.server_port)
    finally:
        _stop_server(server, thread)

    assert result.returncode == 3, result.stderr
    assert remote in result.stdout
    assert local in result.stdout


def test_same_platform_backend_exits_0():
    server, thread = _serve_platform(platform.system())
    try:
        result = _run_platform_script(server.server_port)
    finally:
        _stop_server(server, thread)

    assert result.returncode == 0, result.stderr


def test_unreachable_backend_is_not_a_mismatch():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    result = _run_platform_script(port)

    assert result.returncode == 0, result.stderr


def test_non_json_platform_response_is_not_a_mismatch():
    server, thread = _serve_platform(body=b"not-json")
    try:
        result = _run_platform_script(server.server_port)
    finally:
        _stop_server(server, thread)

    assert result.returncode == 0, result.stderr


def _write_executable(path: Path, content: str) -> None:
    path.write_text(content, encoding="utf-8")
    path.chmod(0o755)


def test_env_check_blocks_cross_platform_backend(tmp_path):
    """伪 ss 报告 12345 被占用、伪 python3 让平台助手返回 3，env-check 必须 exit 2。"""
    fake_bin = tmp_path / "bin"
    fake_bin.mkdir()

    _write_executable(
        fake_bin / "ss",
        "#!/bin/sh\n"
        'echo \'LISTEN 0 128 127.0.0.1:12345 0.0.0.0:* users:(("fake",pid=1,fd=3))\'\n',
    )
    _write_executable(
        fake_bin / "python3",
        "#!/bin/sh\n"
        'case "$*" in\n'
        "  *check_e2e_platform.py*) exit 3 ;;\n"
        '  *"import playwright"*) exit 0 ;;\n'
        '  *"-m playwright"*) exit 0 ;;\n'
        f'  *) exec "{sys.executable}" "$@" ;;\n'
        "esac\n",
    )

    env = os.environ.copy()
    env["PATH"] = f"{fake_bin}{os.pathsep}{env.get('PATH', '')}"
    result = subprocess.run(
        ["bash", str(ENV_CHECK_SCRIPT)],
        capture_output=True,
        text=True,
        timeout=30,
        env=env,
    )

    assert result.returncode == 2, result.stdout + result.stderr
    assert "Windows" in result.stdout or "跨平台" in result.stdout
