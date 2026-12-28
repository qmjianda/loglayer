"""LogLayer 平台 wheel 启动器。

仅负责定位随 wheel 安装的原生可执行文件并透传参数，不解析 LogLayer CLI 选项。
保持 Python 3.6 可解析/导入语法（CentOS 7 EPEL python36 基线）。
"""

import os
import platform
import stat
import subprocess
import sys
from pathlib import Path
from typing import Mapping, Optional, Sequence

from . import LauncherError


def supported_asset_name(system: Optional[str] = None, machine: Optional[str] = None) -> str:
    """返回当前平台内置二进制的文件名；不支持的平台给出可读错误。"""
    system_name = (system if system is not None else platform.system()) or ""
    machine_name = (machine if machine is not None else platform.machine()) or ""
    system_norm = system_name.lower()
    machine_norm = machine_name.lower()

    if system_norm == "linux" and machine_norm in {"x86_64", "amd64"}:
        return "loglayer"
    if system_norm == "windows" and machine_norm in {"x86_64", "amd64", "amd64_64"}:
        return "loglayer.exe"

    raise LauncherError(
        "LogLayer pip 包暂不支持当前平台 "
        f"{system_name or 'unknown'}/{machine_name or 'unknown'}；"
        "目前仅提供 Linux x86_64 与 Windows x64 平台 wheel。"
    )


def _package_bin_dir(package_dir: Path) -> Path:
    return package_dir.resolve() / "_bin"


def _validate_binary(path: Path, *, keep_label: str = "内置二进制") -> Path:
    if not path.is_file():
        raise LauncherError(f"找不到{keep_label}: {path}")
    if os.name == "nt":
        return path.resolve()
    if os.access(path, os.X_OK):
        return path.resolve()
    # wheel 安装器可能不保留可执行位：尝试补齐后复核。
    try:
        mode = path.stat().st_mode
        path.chmod(mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    except OSError as error:
        raise LauncherError(f"{keep_label} 不可执行且无法补齐权限: {path} ({error})") from error
    if not os.access(path, os.X_OK):
        raise LauncherError(f"{keep_label} 不可执行: {path}")
    return path.resolve()


def resolve_binary(
    *,
    env: Optional[Mapping[str, str]] = None,
    package_dir: Optional[Path] = None,
    binary_name: Optional[str] = None,
) -> Path:
    """定位可执行文件：LOGLAYER_BIN 优先，其次包内 `_bin/<asset>`。"""
    merged_env = os.environ if env is None else env
    override = merged_env.get("LOGLAYER_BIN", "").strip()
    if override:
        override_path = Path(override).expanduser()
        return _validate_binary(override_path, keep_label="LOGLAYER_BIN 指定的可执行文件")

    base_dir = package_dir if package_dir is not None else Path(__file__).resolve().parent
    asset_name = binary_name or supported_asset_name()
    return _validate_binary(_package_bin_dir(base_dir) / asset_name, keep_label="内置可执行文件")


def execute_binary(binary: Path, args: Sequence[str]) -> int:
    """执行原生二进制；POSIX 使用 exec 保持信号/退出码语义。"""
    argv = [str(binary)] + list(args)
    if os.name == "nt":
        try:
            return subprocess.call(argv)
        except OSError as error:
            raise LauncherError(f"无法启动内置可执行文件: {binary} ({error})") from error
    try:
        os.execv(str(binary), argv)
    except OSError as error:
        raise LauncherError(f"无法启动内置可执行文件: {binary} ({error})") from error
    return 127  # pragma: no cover - execv 成功不返回


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    try:
        binary = resolve_binary()
        return execute_binary(binary, args)
    except LauncherError as error:
        print(f"[LogLayer] {error}", file=sys.stderr)
        return 2
