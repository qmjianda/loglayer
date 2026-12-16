"""本地服务访问控制策略：Bearer 令牌、只读模式与允许根目录白名单。

配置来源：
- CLI：--token / --read-only / --allowed-root（可重复）
- 环境变量：LOGLAYER_TOKEN / LOGLAYER_READ_ONLY / LOGLAYER_ALLOWED_ROOTS

绑定非回环地址且未配置令牌时自动生成随机令牌，避免局域网/Docker 暴露裸服务；
回环地址无令牌保持零配置兼容。
"""

from __future__ import annotations

import ipaddress
import os
import secrets
from dataclasses import dataclass
from typing import Iterable, Mapping
from urllib.parse import parse_qsl, urlencode, urlsplit, urlunsplit

from fastapi import HTTPException

_TRUTHY_VALUES = {"1", "true", "yes", "on"}


def is_loopback_host(host: str) -> bool:
    """判断监听主机是否属于回环地址（localhost / 127.0.0.0/8 / ::1）。"""
    value = (host or "").strip().lower()
    if value == "localhost":
        return True
    if value.startswith("[") and value.endswith("]"):
        value = value[1:-1]
    try:
        return ipaddress.ip_address(value).is_loopback
    except ValueError:
        return False


def _normalize_path(path: str) -> str:
    expanded = os.path.expanduser(str(path))
    return os.path.normcase(os.path.realpath(os.path.abspath(expanded)))


def _parse_roots(raw_roots: Iterable[str]) -> tuple[str, ...]:
    roots: list[str] = []
    seen: set[str] = set()
    for item in raw_roots:
        if not item or not str(item).strip():
            continue
        normalized = _normalize_path(str(item).strip())
        if normalized not in seen:
            seen.add(normalized)
            roots.append(normalized)
    return tuple(roots)


@dataclass(frozen=True)
class AccessPolicy:
    token: str | None = None
    read_only: bool = False
    allowed_roots: tuple[str, ...] = ()
    generated_token: bool = False

    @classmethod
    def from_env(cls) -> "AccessPolicy":
        """默认策略（模块导入时使用；不触发非回环自动令牌生成）。"""
        return cls.resolve("127.0.0.1")

    @classmethod
    def resolve(
        cls,
        host: str,
        *,
        token: str | None = None,
        read_only: bool = False,
        allowed_roots: Iterable[str] | None = None,
        environ: Mapping[str, str] | None = None,
    ) -> "AccessPolicy":
        env = os.environ if environ is None else environ
        raw_token = token if token is not None else env.get("LOGLAYER_TOKEN")
        resolved_token = (raw_token or "").strip() or None
        env_read_only = env.get("LOGLAYER_READ_ONLY", "").strip().lower() in _TRUTHY_VALUES
        resolved_read_only = bool(read_only) or env_read_only
        raw_roots: list[str] = list(allowed_roots or [])
        env_roots = env.get("LOGLAYER_ALLOWED_ROOTS", "")
        if env_roots:
            raw_roots.extend(env_roots.split(os.pathsep))
        resolved_roots = _parse_roots(raw_roots)
        generated_token = False
        if resolved_token is None and not is_loopback_host(host):
            resolved_token = secrets.token_urlsafe(24)
            generated_token = True
        return cls(
            token=resolved_token,
            read_only=resolved_read_only,
            allowed_roots=resolved_roots,
            generated_token=generated_token,
        )

    def token_matches(self, candidate: str | None) -> bool:
        """常量时间比较候选令牌；未配置令牌时视为不限制。"""
        if not self.token:
            return True
        if candidate is None:
            return False
        return secrets.compare_digest(self.token, candidate)

    def path_allowed(self, path: str) -> bool:
        """目标真实路径位于某个允许根目录内（未配置白名单时不限制）。"""
        if not self.allowed_roots:
            return True
        if not path or not str(path).strip():
            return False
        target = _normalize_path(str(path))
        for root in self.allowed_roots:
            normalized_root = _normalize_path(root)
            try:
                if os.path.commonpath([normalized_root, target]) == normalized_root:
                    return True
            except ValueError:
                continue
        return False

    def require_path(self, path: str) -> None:
        if not self.path_allowed(path):
            raise HTTPException(status_code=403, detail="Path is outside allowed roots")


def url_with_token(url: str, token: str | None) -> str:
    """为访问 URL 追加 token 查询参数（已有查询参数与 fragment 保留）。"""
    if not token:
        return url
    parts = urlsplit(url)
    query = parse_qsl(parts.query, keep_blank_values=True)
    query.append(("token", token))
    return urlunsplit(
        (parts.scheme, parts.netloc, parts.path or "/", urlencode(query), parts.fragment)
    )
