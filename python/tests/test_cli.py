"""LogLayer pip 启动器与平台 wheel 契约测试。"""

from __future__ import annotations

import ast
import contextlib
import io
import os
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

REPO_ROOT = Path(__file__).resolve().parents[2]
PYTHON_DIR = REPO_ROOT / "python"
if str(PYTHON_DIR) not in sys.path:
    sys.path.insert(0, str(PYTHON_DIR))

from loglayer import LauncherError, cli  # noqa: E402


class PlatformAssetTests(unittest.TestCase):
    def test_supported_targets_map_to_expected_binary_names(self) -> None:
        self.assertEqual(cli.supported_asset_name("Linux", "x86_64"), "loglayer")
        self.assertEqual(cli.supported_asset_name("Linux", "amd64"), "loglayer")
        self.assertEqual(cli.supported_asset_name("Windows", "AMD64"), "loglayer.exe")
        self.assertEqual(cli.supported_asset_name("Windows", "x86_64"), "loglayer.exe")

    def test_unsupported_target_fails_clearly(self) -> None:
        with self.assertRaises(LauncherError) as ctx:
            cli.supported_asset_name("Darwin", "arm64")
        self.assertIn("Darwin", str(ctx.exception))
        self.assertIn("arm64", str(ctx.exception))
        with self.assertRaises(LauncherError):
            cli.supported_asset_name("Linux", "aarch64")


class BundledBinaryTests(unittest.TestCase):
    def test_bundled_binary_resolves_inside_package(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            package_dir = Path(raw)
            bin_dir = package_dir / "_bin"
            bin_dir.mkdir()
            binary = bin_dir / "loglayer"
            binary.write_bytes(b"#!/bin/sh\nexit 0\n")
            binary.chmod(0o644)
            resolved = cli.resolve_binary(env={}, package_dir=package_dir, binary_name="loglayer")
            self.assertEqual(resolved, binary.resolve())
            self.assertTrue(os.access(resolved, os.X_OK))

    def test_loglayer_bin_override_takes_precedence(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            script = Path(raw) / "local-loglayer"
            script.write_text("#!/bin/sh\necho override\n", encoding="utf-8")
            script.chmod(0o755)
            resolved = cli.resolve_binary(
                env={"LOGLAYER_BIN": str(script)},
                package_dir=Path(raw),
                binary_name="loglayer",
            )
            self.assertEqual(resolved, script.resolve())

    def test_missing_binary_and_missing_override_fail(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            with self.assertRaises(LauncherError):
                cli.resolve_binary(env={}, package_dir=Path(raw), binary_name="loglayer")
            with self.assertRaises(LauncherError):
                cli.resolve_binary(
                    env={"LOGLAYER_BIN": str(Path(raw) / "missing")},
                    package_dir=Path(raw),
                    binary_name="loglayer",
                )

    def test_main_reports_launcher_error_with_exit_code_2(self) -> None:
        stderr = io.StringIO()
        with mock.patch.object(cli, "resolve_binary", side_effect=LauncherError("boom")):
            with contextlib.redirect_stderr(stderr):
                code = cli.main(["--version"])
        self.assertEqual(code, 2)
        self.assertIn("[LogLayer] boom", stderr.getvalue())

    @unittest.skipIf(os.name == "nt", "POSIX exec script test")
    def test_module_executes_loglayer_bin_override_and_passes_args(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            script = Path(raw) / "fake-loglayer"
            script.write_text('#!/bin/sh\necho "fake $*"\nexit 7\n', encoding="utf-8")
            script.chmod(0o755)
            env = dict(os.environ)
            env["PYTHONPATH"] = str(PYTHON_DIR)
            env["LOGLAYER_BIN"] = str(script)
            result = subprocess.run(
                [sys.executable, "-m", "loglayer", "--version", "extra"],
                capture_output=True,
                text=True,
                env=env,
                check=False,
            )
            self.assertEqual(result.returncode, 7)
            self.assertEqual(result.stdout.strip(), "fake --version extra")


class WheelBuildTests(unittest.TestCase):
    def _build_wheel(self, tmp: Path, platform_name: str, binary_name: str) -> Path:
        binary = tmp / binary_name
        binary.write_bytes(b"fake-native-binary")
        binary.chmod(0o755)
        outdir = tmp / "out"
        result = subprocess.run(
            [
                sys.executable,
                str(REPO_ROOT / "tools" / "build_pip_wheel.py"),
                "--platform",
                platform_name,
                "--binary",
                str(binary),
                "--outdir",
                str(outdir),
            ],
            cwd=str(REPO_ROOT),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        wheels = list(outdir.glob("*.whl"))
        self.assertEqual(len(wheels), 1, result.stdout + result.stderr)
        return wheels[0]

    def test_linux_wheel_contains_executable_binary_and_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            wheel = self._build_wheel(Path(raw), "linux", "loglayer")
            self.assertRegex(wheel.name, r"^loglayer-.+-py3-none-manylinux_2_17_x86_64\.whl$")
            with zipfile.ZipFile(wheel) as zf:
                names = set(zf.namelist())
                self.assertIn("loglayer/_bin/loglayer", names)
                self.assertIn("loglayer/cli.py", names)
                self.assertIn("loglayer/__init__.py", names)
                info = zf.getinfo("loglayer/_bin/loglayer")
                mode = (info.external_attr >> 16) & 0o777
                self.assertTrue(mode & stat.S_IXUSR, f"binary mode not executable: {oct(mode)}")
                metadata = zf.read(
                    next(n for n in names if n.endswith(".dist-info/METADATA"))
                ).decode("utf-8")
                self.assertIn("Name: loglayer", metadata)
                self.assertIn("Requires-Python: >=3.6", metadata)

    def test_windows_wheel_contains_exe(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            wheel = self._build_wheel(Path(raw), "windows", "loglayer.exe")
            self.assertRegex(wheel.name, r"^loglayer-.+-py3-none-win_amd64\.whl$")
            with zipfile.ZipFile(wheel) as zf:
                self.assertIn("loglayer/_bin/loglayer.exe", set(zf.namelist()))

    def test_launcher_sources_are_python36_compatible(self) -> None:
        for name in ("__init__.py", "cli.py", "__main__.py"):
            path = PYTHON_DIR / "loglayer" / name
            source = path.read_text(encoding="utf-8")
            ast.parse(source, filename=str(path), feature_version=(3, 6))
            self.assertNotIn(
                "from __future__ import annotations",
                source,
                f"{name} 不得依赖 Python 3.7+ future annotations",
            )


if __name__ == "__main__":
    unittest.main()
