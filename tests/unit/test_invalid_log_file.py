"""非法日志文件校验、受管转换与 API 契约验收测试。"""

from __future__ import annotations

import hashlib
import json
import os
import time

import pytest
from fastapi.testclient import TestClient

from loglayer import cli as main
from loglayer.text_validation import (
    ConversionCancelled,
    ConversionOutputInvalid,
    ConversionSourceChanged,
    DEFAULT_POLICY_ID,
    _verify_derived_output,
    convert_log_file_snapshot,
    inspect_log_file,
)


def _write(tmp_path, name, data: bytes):
    path = tmp_path / name
    path.write_bytes(data)
    return path


def _convert(path, inspection, tmp_path, **kwargs):
    return convert_log_file_snapshot(
        str(path),
        inspection["snapshot"],
        inspection["encoding"],
        DEFAULT_POLICY_ID,
        str(tmp_path / ".loglayer" / "converted"),
        **kwargs,
    )


def test_legal_encodings_are_valid_even_with_zero_bytes(tmp_path):
    text = "2026-12-26 10:00:00 ERROR 正常日志\n2026-12-26 10:00:01 INFO ok\n"
    cases = [
        ("utf8-bom.log", b"\xef\xbb\xbf" + text.encode("utf-8"), None, "utf-8"),
        ("gbk.log", text.encode("gbk"), None, "gbk"),
        ("u16le.log", b"\x81\xfe" + text.encode("utf-16-le"), None, "utf-16-le"),
        ("u16le-no-bom.log", text.encode("utf-16-le"), None, "utf-16-le"),
    ]
    for name, data, requested, expected in cases:
        path = _write(tmp_path, name, data)
        result = inspect_log_file(str(path), requested)
        assert result["status"] == "valid", name
        assert result["encoding"] == expected
        assert result["invalidBytes"] == 0 and result["nulCount"] == 0


def test_corrupt_and_nul_text_are_convertible(tmp_path):
    corrupt = _write(
        tmp_path,
        "corrupt.log",
        b"2026-12-26 ERROR bad \x81\x00 byte\n2026-12-26 INFO normal line\n",
    )
    result = inspect_log_file(str(corrupt), "utf-8")
    assert result["status"] == "invalid_text"
    assert result["convertible"] is True
    assert result["invalidBytes"] == 1
    assert result["policyId"] == DEFAULT_POLICY_ID
    assert result["samples"][0]["kind"] == "invalid_byte"
    assert result["samples"][0]["byteOffset"] == 21
    assert "\ufffd" in result["preview"]

    # 偶数长度且尾部仅一个 NUL 的 UTF-8 日志不能被误判成 UTF-16。
    nul = _write(tmp_path, "nul.log", b"hello world!\n\x00")
    result = inspect_log_file(str(nul))
    assert result["status"] == "invalid_text"
    assert result["encoding"] == "utf-8"
    assert result["nulCount"] == 1
    assert "\u2400" in result["preview"]


def test_bom_nul_offset_and_utf8_bom_is_not_encoding_mismatch(tmp_path):
    path = _write(tmp_path, "bom-nul.log", b"\xef\xbb\xbfabc\x00\n")
    result = inspect_log_file(str(path), "utf-8")
    assert result["status"] == "invalid_text"
    assert result["samples"][0]["byteOffset"] == 6


@pytest.mark.parametrize(
    "data",
    [
        b"\x7fELF\x02\x01\x01\x00" + b"\x00" * 40,
        b"\x89PNG\r\n\x1a\n" + b"\x00" * 30,
        bytes(range(1, 32)) * 20,
    ],
)
def test_binary_is_rejected(tmp_path, data):
    path = _write(tmp_path, "binary.bin", data)
    result = inspect_log_file(str(path))
    assert result["status"] == "binary"
    assert result["convertible"] is False


def test_manual_wrong_encoding_reports_mismatch_with_candidates(tmp_path):
    path = _write(tmp_path, "gbk.log", "错误日志记录 中文内容 登录失败\n".encode("gbk"))
    result = inspect_log_file(str(path), "utf-8")
    assert result["status"] == "encoding_mismatch"
    assert result["convertible"] is False
    assert "gbk" in result["alternateEncodings"]
    assert result["recommendedEncoding"] == "gbk"


def test_streaming_chunk_boundaries_produce_identical_inspection(tmp_path):
    data = (
        b"2026-12-26 \xe4\xb8 error \x81\xe4\xb8\xad end\n"
        + "第二行中文内容 gbk 边界\n".encode("gbk")
        + b"line with nul \x00 and invalid \x80\x81 tail\n" * 5
    )
    path = _write(tmp_path, "mixed.log", data)
    baseline = inspect_log_file(str(path), "utf-8", chunk_size=1 << 20)
    for size in (1, 2, 3, 7, 64):
        result = inspect_log_file(str(path), "utf-8", chunk_size=size)
        for key in (
            "status",
            "encoding",
            "invalidBytes",
            "nulCount",
            "maxInvalidSpan",
            "samples",
            "preview",
            "previewTruncated",
        ):
            assert result[key] == baseline[key], (size, key)
        assert result["snapshot"]["sha256"] == hashlib.sha256(data).hexdigest()


def test_conversion_output_is_strict_utf8_without_bom_and_matches_preview(tmp_path):
    data = b"\xef\xbb\xbf2026 ERROR \x81 bad\x00line\r\n" + b"x" * 5000 + b"\n"
    path = _write(tmp_path, "broken.log", data)
    inspection = inspect_log_file(str(path))
    assert inspection["previewTruncated"] is True
    record = _convert(path, inspection, tmp_path, chunk_size=2)
    output = open(record["outputPath"], "rb").read()
    assert not output.startswith(b"\xef\xbb\xbf")
    output.decode("utf-8", "strict")
    assert b"\x00" not in output
    text = output.decode("utf-8")
    assert text.startswith(inspection["preview"])
    assert text.startswith("2026 ERROR \ufffd bad\u2400line\r\n")
    assert record["inputBytes"] == len(data)
    assert record["outputBytes"] == len(output)
    assert record["outputSha256"] == hashlib.sha256(output).hexdigest()
    assert record["replacements"] == {
        "invalidBytes": 1,
        "nulCount": 1,
        "total": 2,
    }
    assert _verify_derived_output(record["outputPath"]) == record["outputSha256"]


def test_conversion_append_is_truncated_to_confirmed_cutoff(tmp_path):
    original = b"2026 ERROR bad \x81\n2026 INFO ok\n"
    path = _write(tmp_path, "append.log", original)
    inspection = inspect_log_file(str(path), "utf-8")
    with open(path, "ab") as handle:
        handle.write(b"2026 LATE appended line\n")
    record = _convert(path, inspection, tmp_path)
    output = open(record["outputPath"], "rb").read()
    assert output == b"2026 ERROR bad \xef\xbf\xbd\n2026 INFO ok\n"
    assert b"LATE" not in output
    # 原文件保持不变。
    assert open(path, "rb").read().endswith(b"2026 LATE appended line\n")


@pytest.mark.parametrize("kind", ["rewrite", "truncate", "replace"])
def test_conversion_rejects_changed_or_replaced_source(tmp_path, kind):
    original = b"2026 ERROR bad \x81\n2026 INFO ok\n"
    path = _write(tmp_path, f"{kind}.log", original)
    inspection = inspect_log_file(str(path))
    if kind == "rewrite":
        path.write_bytes(original.replace(b"ERROR", b"FATAL"))
    elif kind == "truncate":
        path.write_bytes(original[:5])
    else:
        replacement = tmp_path / "replacement.log"
        replacement.write_bytes(original)
        os.replace(replacement, path)
    with pytest.raises(ConversionSourceChanged):
        _convert(path, inspection, tmp_path)
    converted_dir = tmp_path / ".loglayer" / "converted"
    leftovers = list(converted_dir.glob("*")) if converted_dir.exists() else []
    assert leftovers == []


def test_conversion_cancel_cleans_up(tmp_path):
    path = _write(tmp_path, "cancel.log", b"ERROR bad \x81\n" * 100)
    inspection = inspect_log_file(str(path), "utf-8")
    with pytest.raises(ConversionCancelled):
        _convert(path, inspection, tmp_path, chunk_size=4, cancel_check=lambda: True)
    converted_dir = tmp_path / ".loglayer" / "converted"
    assert not converted_dir.exists() or list(converted_dir.glob("*")) == []


def test_conversion_service_async_lifecycle(tmp_path):
    path = _write(tmp_path, "async.log", b"ERROR bad \x81\n")
    inspection = inspect_log_file(str(path), "utf-8")
    from loglayer.text_validation import ConversionOperationService

    service = ConversionOperationService(max_workers=1, max_pending=1)
    try:
        operation = service.submit(
            str(path),
            inspection["snapshot"],
            inspection["encoding"],
            DEFAULT_POLICY_ID,
            str(tmp_path / "out"),
        )
        deadline = time.time() + 5
        current = operation
        while time.time() < deadline:
            current = service.get(operation["operationId"])
            if current and current["status"] in {"succeeded", "failed", "cancelled"}:
                break
            time.sleep(0.01)
        assert current["status"] == "succeeded"
        assert current["result"]["ok"] is True
        assert os.path.isfile(current["result"]["outputPath"])
        cancelled = service.cancel(operation["operationId"])
        assert cancelled["status"] == "succeeded"
    finally:
        service.shutdown()


def test_verify_derived_output_rejects_bom_tampering(tmp_path):
    path = _write(tmp_path, "tampered.log", b"\xef\xbb\xbfhello\n")
    with pytest.raises(ConversionOutputInvalid):
        _verify_derived_output(str(path))


def test_open_corrupt_api_returns_422_without_side_effects(tmp_path):
    path = _write(tmp_path, "api-corrupt.log", b"ERROR bad \x81\x00 byte\nINFO normal\n")
    client = TestClient(main.app)
    file_id = "invalid-api-side-effect"
    main.bridge.close_file(file_id)
    before_workspace = main.bridge._workspace_dir
    response = client.post(
        "/api/open_file",
        json={"file_id": file_id, "file_path": str(path), "encoding": "utf-8"},
    )
    assert response.status_code == 422
    body = response.json()
    assert body["ok"] is False
    assert body["code"] == "invalid_text_file"
    assert body["status"] == "invalid_text"
    assert body["inspection"]["convertible"] is True
    assert "outputPath" not in body["inspection"]["snapshot"]
    assert file_id not in main.bridge._sessions
    assert main.bridge._workspace_dir == before_workspace
    assert not (tmp_path / ".loglayer").exists()

    inspected = client.post(
        "/api/inspect_text_file", json={"file_path": str(path), "encoding": "utf-8"}
    )
    assert inspected.status_code == 200
    assert inspected.json()["status"] == "invalid_text"


def test_convert_api_then_open_derived_file(tmp_path):
    path = _write(tmp_path, "api-convert.log", b"ERROR bad \x81\x00 byte\nINFO normal\n")
    client = TestClient(main.app)
    inspected = client.post(
        "/api/inspect_text_file", json={"file_path": str(path), "encoding": "utf-8"}
    ).json()
    response = client.post(
        "/api/convert_invalid_log",
        json={
            "file_path": str(path),
            "encoding": inspected["encoding"],
            "policy_id": inspected["policyId"],
            "snapshot": inspected["snapshot"],
        },
    )
    assert response.status_code == 200
    body = response.json()
    assert body["ok"] is True
    operation_id = body["operation"]["operationId"]
    deadline = time.time() + 5
    operation = None
    while time.time() < deadline:
        operation = client.get(f"/api/convert_log_file/{operation_id}").json()
        if operation["status"] in {"succeeded", "failed", "cancelled"}:
            break
        time.sleep(0.02)
    assert operation["status"] == "succeeded"
    record = operation["result"]
    derived = record["outputPath"]

    file_id = "converted-api-open"
    try:
        opened = client.post(
            "/api/open_file",
            json={"file_id": file_id, "file_path": derived},
        )
        assert opened.status_code == 200 and opened.json() is True
        session = main.bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(timeout=5)
        info = client.get("/api/file_info", params={"file_id": file_id}).json()
        assert info["convertedFrom"]["sourcePath"] == str(path.resolve())
        assert info["convertedFrom"]["policyId"] == DEFAULT_POLICY_ID
        lines = client.post(
            "/api/get_lines_by_indices", json={"file_id": file_id, "indices": [0]}
        ).json()
        assert "\ufffd" in lines[0]["text"]
    finally:
        main.bridge.close_file(file_id)
        try:
            os.remove(derived)
            os.remove(derived + ".json")
        except OSError:
            pass


def test_inspection_cache_hit_miss_and_invalidation(tmp_path, monkeypatch):
    from loglayer import text_validation as tv

    tv.clear_inspection_cache()
    path = _write(tmp_path, "cache.log", b"ERROR bad \x81\x00 byte\nINFO ok\n")
    calls = []
    original = tv._scan_handle

    def counting(*args, **kwargs):
        calls.append(1)
        return original(*args, **kwargs)

    monkeypatch.setattr(tv, "_scan_handle", counting)
    first = inspect_log_file(str(path), "utf-8")
    second = inspect_log_file(str(path), "utf-8")
    assert first == second
    assert len(calls) == 1

    # 修改文件版本后缓存必须失效并重新扫描。
    with open(path, "ab") as handle:
        handle.write(b"INFO appended\n")
    third = inspect_log_file(str(path), "utf-8")
    assert third["snapshot"]["size"] > first["snapshot"]["size"]
    assert len(calls) == 2

    # 不同请求编码使用不同缓存键。
    inspect_log_file(str(path), "gbk")
    assert len(calls) >= 3


def test_inspection_cache_disabled_when_cancel_requested(tmp_path):
    from loglayer import text_validation as tv

    tv.clear_inspection_cache()
    path = _write(tmp_path, "cancel-inspect.log", b"ERROR bad \x81\n" * 10)
    with pytest.raises(ConversionCancelled):
        inspect_log_file(str(path), "utf-8", chunk_size=4, cancel_check=lambda: True)


def test_inspection_concurrency_is_bounded(tmp_path, monkeypatch):
    import threading
    from concurrent.futures import ThreadPoolExecutor
    from loglayer import text_validation as tv

    tv.clear_inspection_cache()
    paths = [_write(tmp_path, f"concurrent-{i}.log", b"ERROR bad \x81\x00 byte\nINFO ok\n") for i in range(6)]
    lock = threading.Lock()
    state = {"active": 0, "peak": 0}
    original = tv._scan_handle

    def slow_scan(*args, **kwargs):
        with lock:
            state["active"] += 1
            state["peak"] = max(state["peak"], state["active"])
        try:
            time.sleep(0.05)
            return original(*args, **kwargs)
        finally:
            with lock:
                state["active"] -= 1

    monkeypatch.setattr(tv, "_scan_handle", slow_scan)
    with ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(lambda p: inspect_log_file(str(p), "utf-8"), paths))
    assert all(item["status"] == "invalid_text" for item in results)
    assert state["peak"] <= tv.MAX_CONCURRENT_INSPECTIONS


def test_conversion_output_permissions_and_fallback_directory(tmp_path, monkeypatch):
    from loglayer import text_validation as tv

    path = _write(tmp_path, "perm.log", b"ERROR bad \x81\n")
    inspection = inspect_log_file(str(path), "utf-8")
    record = _convert(path, inspection, tmp_path)
    if os.name == "posix":
        assert os.stat(record["outputPath"]).st_mode & 0o777 == 0o600
        assert os.stat(record["recordPath"]).st_mode & 0o777 == 0o600
        converted_dir = os.path.dirname(record["outputPath"])
        assert os.stat(converted_dir).st_mode & 0o777 == 0o700

    # 主目录不可写时回退到受管临时目录。
    fallback = tmp_path / "fallback" / "converted"
    monkeypatch.setattr(tv, "fallback_conversion_dir", lambda: str(fallback))
    primary_fail = {"enabled": True}
    real_ready = tv._managed_dir_ready

    def fail_primary(directory):
        if primary_fail["enabled"] and directory.endswith(os.path.join(".loglayer", "converted")):
            raise OSError("read-only workspace")
        return real_ready(directory)

    monkeypatch.setattr(tv, "_managed_dir_ready", fail_primary)
    resolved = tv.resolve_conversion_output_dir(str(path))
    assert resolved == str(fallback)
    assert os.path.isdir(fallback)

    # 启动清理移除 fallback 中的孤儿临时文件和孤立记录/派生文件。
    orphan_tmp = os.path.join(str(fallback), ".tmp-orphan.log")
    orphan_out = os.path.join(str(fallback), "converted-1-dead.log")
    orphan_record = os.path.join(str(fallback), "converted-2-dead.log.json")
    for target in (orphan_tmp, orphan_out, orphan_record):
        with open(target, "w", encoding="utf-8") as handle:
            handle.write("orphan")
    tv.cleanup_startup_conversions()
    assert not os.path.exists(orphan_tmp)
    assert not os.path.exists(orphan_out)
    assert not os.path.exists(orphan_record)


def test_convert_api_rejects_read_only_and_outside_allowed_roots(tmp_path):
    from loglayer.access import AccessPolicy

    path = _write(tmp_path, "policy.log", b"ERROR bad \x81\x00 byte\nINFO ok\n")
    inspected = inspect_log_file(str(path), "utf-8")
    client = TestClient(main.app)
    original_policy = main.app.state.access_policy
    payload = {
        "file_path": str(path),
        "encoding": inspected["encoding"],
        "policy_id": inspected["policyId"],
        "snapshot": inspected["snapshot"],
    }
    try:
        main.app.state.access_policy = AccessPolicy(read_only=True)
        readonly = client.post("/api/convert_invalid_log", json=payload)
        assert readonly.status_code == 403

        main.app.state.access_policy = AccessPolicy(allowed_roots=(str(tmp_path / "allowed"),))
        (tmp_path / "allowed").mkdir(exist_ok=True)
        outside = client.post("/api/convert_invalid_log", json=payload)
        assert outside.status_code == 403
        outside_inspect = client.post(
            "/api/inspect_text_file", json={"file_path": str(path), "encoding": "utf-8"}
        )
        assert outside_inspect.status_code == 403
        outside_open = client.post(
            "/api/open_file",
            json={"file_id": "outside-root", "file_path": str(path), "encoding": "utf-8"},
        )
        assert outside_open.status_code == 403
        assert "outside-root" not in main.bridge._sessions
    finally:
        main.app.state.access_policy = original_policy


def test_encoding_switch_failure_preserves_existing_session(tmp_path):
    from loglayer.bridge import FileBridge
    from tests.unit.test_file_encoding import _open_file, _wait_for

    path = _write(tmp_path, "switch-broken.log", "错误日志记录 中文内容 登录失败\n".encode("gbk"))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "switch", path)
        assert session.encoding == "gbk"
        before_encoding = session.encoding
        before_source = session.path
        result = bridge.set_file_encoding_detailed("switch", "utf-8")
        assert result["ok"] is False
        assert result["code"] == "encoding_mismatch"
        assert result.get("status") == "encoding_mismatch"
        assert session.encoding == before_encoding
        assert session.path == before_source
        assert "switch" in bridge._sessions
        assert bridge.set_file_encoding("switch", "utf-8") is False
    finally:
        bridge.close_file("switch")


def test_conversion_cancel_after_publish_removes_artifacts(tmp_path, monkeypatch):
    import threading
    from loglayer import text_validation as tv

    path = _write(tmp_path, "race.log", b"ERROR bad \x81\n" * 20)
    inspection = inspect_log_file(str(path), "utf-8")
    service = tv.ConversionOperationService(max_workers=1, max_pending=2)
    started = threading.Event()
    proceed = threading.Event()
    holder: dict = {}
    original = tv.convert_log_file_snapshot

    def wrapped(*args, **kwargs):
        record = original(*args, **kwargs)
        started.set()
        proceed.wait(timeout=5)
        service.cancel(holder["operationId"])
        return record

    monkeypatch.setattr(tv, "convert_log_file_snapshot", wrapped)
    try:
        output_dir = tmp_path / ".loglayer" / "converted"
        operation = service.submit(
            str(path),
            inspection["snapshot"],
            inspection["encoding"],
            DEFAULT_POLICY_ID,
            str(output_dir),
        )
        holder["operationId"] = operation["operationId"]
        assert started.wait(timeout=5)
        proceed.set()
        deadline = time.time() + 5
        current = operation
        while time.time() < deadline:
            current = service.get(operation["operationId"])
            if current and current["status"] in {"succeeded", "failed", "cancelled"}:
                break
            time.sleep(0.01)
        assert current["status"] == "cancelled"
        assert current.get("result") is None
        assert not output_dir.exists() or list(output_dir.glob("*")) == []
    finally:
        service.shutdown()


def test_bridge_start_conversion_uses_fallback_dir_and_validates_snapshot(tmp_path, monkeypatch):
    from loglayer.bridge import FileBridge
    import loglayer.bridge.file_bridge as fb_module

    path = _write(tmp_path, "fallback-api.log", b"ERROR bad \x81\x00 byte\nINFO ok\n")
    inspection = inspect_log_file(str(path), "utf-8")
    fallback = tmp_path / "managed-temp-converted"
    monkeypatch.setattr(fb_module, "resolve_conversion_output_dir", lambda _path: str(fallback))
    bridge = FileBridge()
    try:
        bad = bridge.start_log_conversion(
            str(path), "utf-8", DEFAULT_POLICY_ID, {"cutoffByte": -1, "sha256": "abc"}
        )
        assert bad == {"ok": False, "code": "invalid_snapshot", "status": "invalid_request"}

        started = bridge.start_log_conversion(
            str(path), "utf-8", DEFAULT_POLICY_ID, inspection["snapshot"]
        )
        assert started["ok"] is True
        operation_id = started["operation"]["operationId"]
        deadline = time.time() + 5
        current = None
        while time.time() < deadline:
            current = bridge.get_log_conversion(operation_id)
            if current and current["status"] in {"succeeded", "failed", "cancelled"}:
                break
            time.sleep(0.01)
        assert current["status"] == "succeeded"
        assert current["result"]["outputPath"].startswith(str(fallback))

        monkeypatch.setattr(
            fb_module,
            "resolve_conversion_output_dir",
            lambda _path: (_ for _ in ()).throw(OSError("disk full")),
        )
        unavailable = bridge.start_log_conversion(
            str(path), "utf-8", DEFAULT_POLICY_ID, inspection["snapshot"]
        )
        assert unavailable["code"] == "output_unavailable"
    finally:
        bridge.shutdown_conversions()


def test_read_only_blocks_conversion_and_cancel_but_allows_inspect(tmp_path):
    from loglayer.access import AccessPolicy

    path = _write(tmp_path, "readonly.log", b"ERROR bad \x81\x00 byte\nINFO ok\n")
    inspected = inspect_log_file(str(path), "utf-8")
    client = TestClient(main.app)
    original = main.app.state.access_policy
    payload = {
        "file_path": str(path),
        "encoding": inspected["encoding"],
        "policy_id": inspected["policyId"],
        "snapshot": inspected["snapshot"],
    }
    try:
        main.app.state.access_policy = AccessPolicy(read_only=True)
        assert client.post("/api/convert_log_file", json=payload).status_code == 403
        assert client.post("/api/convert_invalid_log", json=payload).status_code == 403
        assert client.post(
            "/api/convert_log_file/cancel", json={"operation_id": "conv-1"}
        ).status_code == 403
        assert client.post(
            "/api/convert_invalid_log/cancel", json={"operation_id": "conv-1"}
        ).status_code == 403
        inspect_res = client.post(
            "/api/inspect_text_file", json={"file_path": str(path), "encoding": "utf-8"}
        )
        assert inspect_res.status_code == 200
        assert inspect_res.json()["status"] == "invalid_text"
        missing = client.post(
            "/api/inspect_text_file",
            json={"file_path": str(tmp_path / "missing.log"), "encoding": "utf-8"},
        )
        assert missing.status_code == 404
        assert missing.json()["code"] == "file_not_found"
    finally:
        main.app.state.access_policy = original


def test_noninteractive_cli_rejects_invalid_file_without_starting_or_converting(
    tmp_path, monkeypatch, capsys
):
    import sys

    path = _write(tmp_path, "cli-invalid.log", b"ERROR bad \x81\x00 byte\nINFO ok\n")
    original_policy = main.app.state.access_policy
    queued = []
    monkeypatch.setattr(main, "_port_in_use", lambda _port: False)
    monkeypatch.setattr(main, "queue_cli_paths", lambda paths: queued.append(list(paths)))
    monkeypatch.setattr(
        sys,
        "argv",
        ["loglayer", "--no-browser", "--host", "127.0.0.1", str(path)],
    )
    with pytest.raises(SystemExit) as exc:
        main.main()
    assert exc.value.code == 1
    out = capsys.readouterr().out
    assert "invalid_text_file" in out
    assert queued == []
    assert not (tmp_path / ".loglayer").exists()
    main.app.state.access_policy = original_policy


def test_slow_inspection_does_not_block_other_reads_or_leak_concurrent_sessions(
    tmp_path, monkeypatch
):
    import threading
    from loglayer.bridge import FileBridge
    from loglayer import text_validation as tv

    slow = tmp_path / "slow-invalid.log"
    slow.write_bytes(b"ERROR slow \x81\x00 byte\n" * 200)
    good = tmp_path / "fast-valid.log"
    good.write_bytes(b"hello valid line\n")
    bridge = FileBridge()
    entered = threading.Event()
    release = threading.Event()
    original_scan = tv._scan_handle

    def gated_scan(handle, encoding, **kwargs):
        # 只阻塞显式 utf-8 的 slow 文件校验，避免影响 valid 文件检测。
        if encoding == "utf-8" and os.path.basename(handle.name) == slow.name:
            entered.set()
            assert release.wait(timeout=5)
        return original_scan(handle, encoding, **kwargs)

    monkeypatch.setattr(tv, "_scan_handle", gated_scan)
    try:
        slow_result: dict = {}

        def run_slow():
            slow_result.update(bridge.open_file_detailed("slow", str(slow), "utf-8"))

        worker = threading.Thread(target=run_slow)
        worker.start()
        assert entered.wait(timeout=5)
        # 慢校验进行中，其他文件打开/读取不受全局桥接锁阻塞
        fast_result = bridge.open_file_detailed("fast", str(good))
        assert fast_result["ok"] is True
        assert "fast" in bridge._sessions
        release.set()
        worker.join(timeout=5)
        assert slow_result["code"] == "invalid_text_file"
        assert "slow" not in bridge._sessions

        # 并发打开同一 file_id：只保留一个完整会话且旧会话被关闭
        sessions_before = []
        barrier = threading.Barrier(2)

        def open_same():
            barrier.wait(timeout=5)
            sessions_before.append(bridge.open_file_detailed("same", str(good)))

        workers = [threading.Thread(target=open_same) for _ in range(2)]
        for item in workers:
            item.start()
        for item in workers:
            item.join(timeout=5)
        assert all(item["ok"] for item in sessions_before)
        winner = bridge._sessions["same"]
        worker_obj = winner.workers.get("indexing")
        if worker_obj:
            worker_obj.wait(timeout=5)
        assert not winner.closed
        assert bridge._sessions["same"] is winner
    finally:
        release.set()
        bridge.close_file("fast")
        bridge.close_file("same")
        bridge.shutdown_conversions()


def test_repeated_and_large_streaming_conversion_is_byte_identical(tmp_path):
    line = b"2026-12-26 ERROR bad \x81\x80\x00 byte\n" + "normal 中文 line\n".encode("utf-8")
    data = line * 4000  # ~180KB，多块边界与稳定输出
    path = _write(tmp_path, "large-stream.log", data)
    inspection = inspect_log_file(str(path), "utf-8", chunk_size=97)
    assert len(inspection["preview"]) <= 4096
    assert inspection["previewTruncated"] is True
    first = _convert(path, inspection, tmp_path, chunk_size=3)
    second = _convert(path, inspection, tmp_path, chunk_size=4096)
    first_bytes = open(first["outputPath"], "rb").read()
    second_bytes = open(second["outputPath"], "rb").read()
    assert first_bytes == second_bytes
    assert first["outputSha256"] == second["outputSha256"]
    assert first["replacements"] == second["replacements"]
    assert b"\x00" not in first_bytes
    assert not first_bytes.startswith(b"\xef\xbb\xbf")
    first_bytes.decode("utf-8", "strict")
    assert first["inputBytes"] == len(data)


def test_converted_metadata_describes_valid_record_and_rejects_tampered(tmp_path):
    from loglayer.text_validation import conversion_record_for, converted_metadata_for

    path = _write(tmp_path, "meta.log", b"ERROR bad \x81\x00\n")
    inspection = inspect_log_file(str(path), "utf-8")
    record = _convert(path, inspection, tmp_path)
    metadata = converted_metadata_for(record["outputPath"])
    assert metadata is not None
    assert metadata["isConverted"] is True
    assert metadata["convertedFrom"]["sourcePath"] == str(path.resolve())
    assert metadata["convertedFrom"]["policyId"] == DEFAULT_POLICY_ID
    assert metadata["convertedFrom"]["replacements"] == {
        "invalidBytes": 1,
        "nulCount": 1,
        "total": 2,
    }
    assert metadata["convertedFrom"]["recordPath"] == record["recordPath"]
    assert conversion_record_for(record["outputPath"])["schemaVersion"] == 1

    tampered = tmp_path / "tampered-record.log"
    tampered.write_text("ok\n", encoding="utf-8")
    with open(str(tampered) + ".json", "w", encoding="utf-8") as handle:
        json.dump({**record, "schemaVersion": 99, "outputPath": str(tampered)}, handle)
    assert conversion_record_for(str(tampered)) is None
    assert converted_metadata_for(str(tampered)) is None


def test_concurrent_encoding_switch_with_close_reports_closed_session(tmp_path, monkeypatch):
    import threading
    from loglayer.bridge import FileBridge
    import loglayer.bridge.file_bridge as fb_module
    from tests.unit.test_file_encoding import _open_file

    path = _write(tmp_path, "switch-close.log", b"2026 INFO plain ascii line\n")
    bridge = FileBridge()
    entered = threading.Event()
    release = threading.Event()
    original_inspect = fb_module.inspect_log_file

    def gated_inspect(file_path, requested=None, **kwargs):
        entered.set()
        assert release.wait(timeout=5)
        return original_inspect(file_path, requested, **kwargs)

    try:
        session, _ = _open_file(bridge, "race-switch", path)
        monkeypatch.setattr(fb_module, "inspect_log_file", gated_inspect)
        result: dict = {}

        def run_switch():
            result.update(bridge.set_file_encoding_detailed("race-switch", "gbk"))

        thread = threading.Thread(target=run_switch)
        thread.start()
        assert entered.wait(timeout=5)
        bridge.close_file("race-switch")
        assert session.closed
        release.set()
        thread.join(timeout=5)
        assert result["ok"] is False
        assert result["code"] == "session_closed"
        assert "race-switch" not in bridge._sessions
    finally:
        release.set()
        bridge.close_file("race-switch")
        bridge.shutdown_conversions()


def test_conversion_output_dir_rejects_symlink_escape_to_fallback(tmp_path, monkeypatch):
    from loglayer import text_validation as tv

    source_dir = tmp_path / "src"
    source_dir.mkdir()
    outside = tmp_path / "outside"
    outside.mkdir()
    path = _write(source_dir, "escape.log", b"ERROR bad \x81\x00\n")
    os.symlink(outside, source_dir / ".loglayer", target_is_directory=True)
    fallback = tmp_path / "fallback-converted"
    monkeypatch.setattr(tv, "fallback_conversion_dir", lambda: str(fallback))

    resolved = tv.resolve_conversion_output_dir(str(path))

    assert resolved == str(fallback)
    assert fallback.is_dir()
    assert list(outside.iterdir()) == []


def test_utf16_invalid_conversion_preserves_crlf_and_replaces_surrogate_nul(tmp_path):
    data = (
        b"\xff\xfe"
        + "2026 ERROR 中文\r\n".encode("utf-16-le")
        + b"\x00\xd8"  # 未配对代理项
        + b"\x00\x00"  # 解码后的 NUL
        + "INFO tail\r\n".encode("utf-16-le")
    )
    path = _write(tmp_path, "utf16-broken.log", data)
    inspection = inspect_log_file(str(path), "utf-16-le")
    assert inspection["status"] == "invalid_text"
    assert inspection["invalidBytes"] == 2
    assert inspection["nulCount"] == 1
    assert inspection["convertible"] is True
    record = _convert(path, inspection, tmp_path)
    text = open(record["outputPath"], "rb").read().decode("utf-8", "strict")
    assert "\r\n" in text
    assert "\u2400" in text
    assert "\ufffd" in text
    assert text.startswith("2026 ERROR 中文\r\n")
    assert text.endswith("INFO tail\r\n")
    assert record["replacements"] == {"invalidBytes": 2, "nulCount": 1, "total": 3}


def test_publish_and_verify_failures_clean_temp_and_published_artifacts(tmp_path, monkeypatch):
    from loglayer import text_validation as tv

    path = _write(tmp_path, "fail-clean.log", b"ERROR bad \x81\x00\n")
    inspection = inspect_log_file(str(path), "utf-8")
    output_dir = tmp_path / ".loglayer" / "converted"

    real_replace = os.replace

    def fail_final_publish(src, dst):
        if str(dst).endswith(".log"):
            raise OSError("disk full during publish")
        return real_replace(src, dst)

    monkeypatch.setattr(tv.os, "replace", fail_final_publish)
    with pytest.raises(OSError):
        _convert(path, inspection, tmp_path)
    assert not output_dir.exists() or list(output_dir.glob("*")) == []
    monkeypatch.setattr(tv.os, "replace", real_replace)

    def fail_verify(_derived):
        raise ConversionOutputInvalid("output hash mismatch")

    monkeypatch.setattr(tv, "_verify_derived_output", fail_verify)
    with pytest.raises(ConversionOutputInvalid):
        _convert(path, inspection, tmp_path)
    assert not output_dir.exists() or list(output_dir.glob("*")) == []
