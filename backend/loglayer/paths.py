"""运行时资源路径解析。

wheel 内资源位于 `loglayer/assets/`（构建时生成）；源码运行时回退到仓库
根目录的 `dist/` 与 `bin/`，便于开发调试。
"""

from pathlib import Path


def package_dir() -> Path:
    return Path(__file__).resolve().parent


def asset_dir() -> Path:
    return package_dir() / "assets"


def repo_root() -> Path:
    # backend/loglayer/paths.py -> parents[0]=backend, parents[1]=repo root
    return package_dir().parents[1]


def resolve_www_dir() -> Path | None:
    """返回可挂载的前端静态目录；开发模式未构建时返回 None。"""
    for candidate in (asset_dir() / "www", repo_root() / "dist"):
        if (candidate / "index.html").is_file():
            return candidate
    return None


def bin_candidates() -> list[str]:
    """ripgrep 候选根目录（其下按平台分 windows/linux 子目录）。"""
    return [str(asset_dir() / "bin"), str(repo_root() / "bin")]
