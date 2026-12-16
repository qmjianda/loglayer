"""local-access-security 单元验收测试。

覆盖 AccessPolicy 的令牌解析、回环判断、白名单路径校验与 URL 凭据拼接。
"""

from __future__ import annotations

import os

import pytest
from fastapi import HTTPException

from loglayer.access import AccessPolicy, is_loopback_host, url_with_token


def test_no_allowed_roots_allows_any_path(tmp_path):
    policy = AccessPolicy()
    assert policy.path_allowed(str(tmp_path / "any.log")) is True


def test_allowed_root_accepts_nested_and_root_itself(tmp_path):
    root = tmp_path / "root"
    nested = root / "sub" / "app.log"
    nested.parent.mkdir(parents=True)
    nested.write_text("x", encoding="utf-8")
    policy = AccessPolicy(allowed_roots=(str(root),))

    assert policy.path_allowed(str(root)) is True
    assert policy.path_allowed(str(nested)) is True
    assert policy.path_allowed(str(nested.parent / ".." / "sub" / "app.log")) is True
    assert policy.path_allowed("") is False


def test_allowed_root_rejects_outside_and_prefix_lookalike(tmp_path):
    root = tmp_path / "root"
    root.mkdir()
    lookalike = tmp_path / "root-evil" / "app.log"
    lookalike.parent.mkdir()
    lookalike.write_text("x", encoding="utf-8")
    policy = AccessPolicy(allowed_roots=(str(root),))

    assert policy.path_allowed(str(lookalike)) is False
    assert policy.path_allowed(str(root / ".." / "escape.log")) is False
    with pytest.raises(HTTPException) as exc:
        policy.require_path(str(lookalike))
    assert exc.value.status_code == 403


def test_allowed_root_rejects_symlink_escape(tmp_path):
    root = tmp_path / "root"
    root.mkdir()
    outside = tmp_path / "outside.log"
    outside.write_text("secret", encoding="utf-8")
    link = root / "link.log"
    try:
        link.symlink_to(outside)
    except (OSError, NotImplementedError):
        pytest.skip("symlink unavailable")
    policy = AccessPolicy(allowed_roots=(str(root),))

    assert policy.path_allowed(str(link)) is False
    with pytest.raises(HTTPException):
        policy.require_path(str(link))


def test_from_env_parses_token_read_only_and_roots(monkeypatch, tmp_path):
    root_a = tmp_path / "a"
    root_b = tmp_path / "b"
    root_a.mkdir()
    root_b.mkdir()
    monkeypatch.setenv("LOGLAYER_TOKEN", "env-token")
    monkeypatch.setenv("LOGLAYER_READ_ONLY", "1")
    monkeypatch.setenv(
        "LOGLAYER_ALLOWED_ROOTS", os.pathsep.join([str(root_a), str(root_b)])
    )

    policy = AccessPolicy.from_env()

    assert policy.token == "env-token"
    assert policy.read_only is True
    assert policy.allowed_roots == (
        str(root_a.resolve()),
        str(root_b.resolve()),
    )


def test_from_env_defaults_open(monkeypatch):
    for key in ("LOGLAYER_TOKEN", "LOGLAYER_READ_ONLY", "LOGLAYER_ALLOWED_ROOTS"):
        monkeypatch.delenv(key, raising=False)

    policy = AccessPolicy.from_env()

    assert policy.token is None
    assert policy.read_only is False
    assert policy.allowed_roots == ()


def test_loopback_hosts_keep_open_without_auto_token():
    for host in ("127.0.0.1", "127.0.0.2", "localhost", "::1", "[::1]"):
        assert is_loopback_host(host) is True
        policy = AccessPolicy.resolve(host)
        assert policy.token is None
        assert policy.generated_token is False

    assert is_loopback_host("0.0.0.0") is False
    assert is_loopback_host("192.168.1.10") is False


def test_non_loopback_without_token_generates_random_token(monkeypatch):
    for key in ("LOGLAYER_TOKEN", "LOGLAYER_READ_ONLY", "LOGLAYER_ALLOWED_ROOTS"):
        monkeypatch.delenv(key, raising=False)
    first = AccessPolicy.resolve("0.0.0.0")
    second = AccessPolicy.resolve("0.0.0.0")

    assert first.token and second.token
    assert first.generated_token is True
    assert first.token != second.token


def test_explicit_token_wins_on_non_loopback(monkeypatch):
    for key in ("LOGLAYER_TOKEN", "LOGLAYER_READ_ONLY", "LOGLAYER_ALLOWED_ROOTS"):
        monkeypatch.delenv(key, raising=False)
    policy = AccessPolicy.resolve("0.0.0.0", token="my-token")

    assert policy.token == "my-token"
    assert policy.generated_token is False


def test_resolve_merges_env_and_cli_roots_and_read_only(tmp_path):
    root_a = tmp_path / "a"
    root_b = tmp_path / "b"
    root_a.mkdir()
    root_b.mkdir()
    policy = AccessPolicy.resolve(
        "127.0.0.1",
        read_only=True,
        allowed_roots=[str(root_a)],
        environ={"LOGLAYER_ALLOWED_ROOTS": str(root_b)},
    )

    assert policy.read_only is True
    assert set(policy.allowed_roots) == {str(root_a.resolve()), str(root_b.resolve())}


def test_token_matches_when_configured_and_open_without_token():
    policy = AccessPolicy(token="secret")
    assert policy.token_matches("secret") is True
    assert policy.token_matches("wrong") is False
    assert policy.token_matches(None) is False
    assert AccessPolicy().token_matches(None) is True


def test_url_with_token_appends_and_preserves_query():
    assert (
        url_with_token("http://127.0.0.1:12345", "abc")
        == "http://127.0.0.1:12345/?token=abc"
    )
    assert (
        url_with_token("http://localhost:3000/?foo=1#frag", "abc")
        == "http://localhost:3000/?foo=1&token=abc#frag"
    )
    assert url_with_token("http://127.0.0.1:12345", None) == "http://127.0.0.1:12345"


def test_cli_build_parser_parses_access_flags():
    from loglayer.cli import build_parser

    parser = build_parser()
    args = parser.parse_args(
        [
            "--token",
            "t1",
            "--read-only",
            "--allowed-root",
            "/a",
            "--allowed-root",
            "/b",
        ]
    )

    assert args.token == "t1"
    assert args.read_only is True
    assert args.allowed_root == ["/a", "/b"]

    defaults = parser.parse_args([])
    assert defaults.token is None
    assert defaults.read_only is False
    assert defaults.allowed_root == []
