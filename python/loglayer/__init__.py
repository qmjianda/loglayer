"""LogLayer pip 启动器包。"""

__version__ = "0.5.2"


class LauncherError(RuntimeError):
    """启动器无法定位或启动内置二进制时抛出的可读错误。"""
