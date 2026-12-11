import json
import os
import threading
from array import array
from io import BytesIO

import pytest

from loglayer.bridge.file_watch import WatchReader, capture_snapshot, classify_change, scan_append
from loglayer.bridge.workers import IndexingWorker


def committed_snapshot(path):
    with path.open("rb") as handle:
        return capture_snapshot(handle)


def test_append_before_first_check(tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    assert classify_change(path, baseline) == "unchanged"
    with path.open("ab") as handle:
        handle.write(b"second\n")
    assert classify_change(path, baseline) == "append"
    assert baseline.size == len(b"first\n")


@pytest.mark.parametrize("content", [b"", b"fi"])
def test_truncation(tmp_path, content):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    path.write_bytes(content)
    assert classify_change(path, baseline) == "truncate"


@pytest.mark.parametrize("content", [b"first\n", b"first\nsecond\n"])
def test_replacement_even_with_matching_prefix(tmp_path, content):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    replacement = tmp_path / "new.log"
    replacement.write_bytes(content)
    replacement.replace(path)
    assert classify_change(path, baseline) == "replace"


def test_modified_prefix_rebuilds_even_if_file_grows(tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    path.write_bytes(b"other\nsecond\n")
    assert classify_change(path, baseline) == "rewrite"


def test_same_size_rewrite(tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    path.write_bytes(b"other\n")
    current = path.stat()
    os.utime(path, ns=(current.st_atime_ns, baseline.mtime_ns + 2_000_000_000))
    assert classify_change(path, baseline) == "rewrite"


def test_path_disappears_then_returns(tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    baseline = committed_snapshot(path)
    rotated = tmp_path / "app.log.1"
    path.rename(rotated)
    assert classify_change(path, baseline) == "unavailable"
    path.write_bytes(b"first\n")
    assert classify_change(path, baseline) == "replace"


def test_missing_baseline_never_assumes_append(tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    assert classify_change(path, None) == "rewrite"


def test_open_session_preserves_baseline_before_watch_starts(bridge, tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    indexed = threading.Event()
    bridge.fileLoaded.connect(lambda *_: indexed.set())
    assert bridge.open_file("app", str(path))
    try:
        assert indexed.wait(timeout=5)
        session = bridge._sessions["app"]
        assert len(session.line_offsets) == 1
        with path.open("ab") as handle:
            handle.write(b"second\n")
        assert classify_change(path, session.watch_baseline) == "append"
    finally:
        bridge.close_file("app")


@pytest.mark.parametrize(
    ("initial", "batches", "expected"),
    [
        (b"", [b"\n", b"a\n"], [(1, False), (1, False)]),
        (b"first\n", [b"next\n", b"\nlast"], [(1, False), (2, False)]),
        (b"first", [b" text\r", b"\nnext"], [(0, True), (1, True)]),
        (b"\xe4", [b"\xb8", b"\xad\n"], [(0, True), (0, True)]),
    ],
)
def test_appended_offsets_match_reopening(initial, batches, expected):
    def reopen(content):
        if not content:
            return array("Q")
        worker = IndexingWorker(content, len(content))
        results = []
        worker.finished.connect(results.append)
        worker.run()
        return results[0]["offsets"]

    content = initial
    offsets = reopen(content)
    for batch, (line_count, touched_last_line) in zip(batches, expected):
        old_size = len(content)
        ended_with_newline = content.endswith(b"\n")
        content += batch
        delta = scan_append(BytesIO(content), old_size, len(content), ended_with_newline)
        assert len(delta.offsets) == line_count
        assert delta.touched_last_line is touched_last_line
        offsets.extend(delta.offsets)
        assert offsets == reopen(content)
        ends = [*offsets[1:], len(content)]
        decoded = [
            content[start:end].decode("utf-8", errors="replace").rstrip("\r\n")
            for start, end in zip(offsets, ends)
        ]
        assert decoded == [line.decode("utf-8", errors="replace").rstrip("\r")
                           for line in content.removesuffix(b"\n").split(b"\n")]


def test_append_scan_reads_only_target_range_and_returns_only_new_offsets():
    class TracedFile(BytesIO):
        def read(self, size=-1):
            reads.append((self.tell(), size))
            return super().read(size)

    for old_size in (2, 2_000_000):
        reads = []
        handle = TracedFile(b"x\n" * (old_size // 2) + b"a\nb\nlater\n")
        delta = scan_append(handle, old_size, old_size + 4, True)
        assert reads == [(old_size, 4)]
        assert list(delta.offsets) == [old_size, old_size + 2]


def test_append_scan_rejects_incomplete_read():
    with pytest.raises(OSError):
        scan_append(BytesIO(b"a\nb"), 2, 4, True)


def open_test_session(bridge, file_id, path):
    indexed = threading.Event()

    def callback(loaded_id, *_):
        if loaded_id == file_id:
            indexed.set()

    bridge.fileLoaded.connect(callback)
    try:
        assert bridge.open_file(file_id, str(path))
        assert indexed.wait(timeout=5)
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(timeout=5)
        return session
    finally:
        bridge.fileLoaded.disconnect(callback)


def test_watched_reads_use_committed_eof_and_reject_truncation(bridge, tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\nlast")
    session = open_test_session(bridge, "app", path)
    try:
        assert session.mmap is not None
        assert session.use_watch_reader()
        assert session.mmap is None
        with path.open("ab") as writer:
            writer.write(b" extended\n")
        assert json.loads(bridge.read_processed_lines("app", 1, 1))[0]["content"] == "last"
        assert json.loads(bridge.get_lines_by_indices("app", [1]))[0]["text"] == "last"
        path.write_bytes(b"tiny")
        # Even a cached line must not be reported as a successful live read.
        assert json.loads(bridge.read_processed_lines("app", 1, 1)) == {
            "error": "file_view_unavailable",
        }
    finally:
        bridge.close_file("app")


def test_session_close_does_not_invalidate_another_sessions_mapping(bridge, tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    watched = open_test_session(bridge, "watch", path)
    other = open_test_session(bridge, "other", path)
    try:
        assert watched.use_watch_reader()
        handle = watched.watch_reader.handle
        bridge.close_file("watch")
        assert handle.closed
        assert not other.mmap.closed
        assert json.loads(bridge.read_processed_lines("other", 0, 1))[0]["index"] == 0
    finally:
        bridge.close_file("watch")
        bridge.close_file("other")


def test_short_watch_read_cannot_return_partial_row():
    reader = WatchReader(BytesIO(b"ab"))
    with pytest.raises(OSError, match="shortened"):
        reader.read(0, 4, 4, 4)


def test_rotated_path_does_not_supply_bytes_for_old_index(bridge, tmp_path):
    path = tmp_path / "app.log"
    path.write_bytes(b"old first\nold second\n")
    session = open_test_session(bridge, "app", path)
    try:
        assert session.use_watch_reader()
        handle = session.file_obj
        replacement = tmp_path / "new.log"
        replacement.write_bytes(b"new first\nnew second\nmore\n")
        path.rename(path.with_suffix(".old"))
        replacement.rename(path)
        assert classify_change(path, session.watch_baseline) == "replace"
        rows = json.loads(bridge.get_lines_by_indices("app", [0, 1]))
        assert rows in (
            {"error": "file_view_unavailable"},
            [{"index": 0, "text": "old first"}, {"index": 1, "text": "old second"}],
        )
    finally:
        bridge.close_file("app")
    assert handle.closed


def test_close_does_not_release_handle_during_read(bridge, tmp_path, monkeypatch):
    path = tmp_path / "app.log"
    path.write_bytes(b"first\n")
    session = open_test_session(bridge, "app", path)
    assert session.use_watch_reader()
    handle = session.file_obj
    reading = threading.Event()
    closing = threading.Event()
    release = threading.Event()
    original_read = session.watch_reader.read
    original_close = session.close
    results = []

    def blocked_read(*args):
        reading.set()
        assert release.wait(5)
        return original_read(*args)

    def close(*args):
        closing.set()
        return original_close(*args)

    monkeypatch.setattr(session.watch_reader, "read", blocked_read)
    monkeypatch.setattr(session, "close", close)
    read_thread = threading.Thread(
        target=lambda: results.append(json.loads(bridge.read_processed_lines("app", 0, 1)))
    )
    close_thread = threading.Thread(target=bridge.close_file, args=("app",))
    read_thread.start()
    try:
        assert reading.wait(5)
        close_thread.start()
        assert closing.wait(5)
        assert not handle.closed
    finally:
        release.set()
        read_thread.join(5)
        if close_thread.ident is not None:
            close_thread.join(5)
        bridge.close_file("app")
    assert handle.closed
    assert results == [[{"index": 0, "content": "first "}]]
