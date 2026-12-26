"""索引期间管线隔离验收测试。

对应 spec: loading-skeletons → "索引进度不被提前管线信号清除"。
"""

import json
import threading
import time

import loglayer.bridge.file_bridge as file_bridge_mod
from loglayer.bridge import FileBridge


def _wait_until(predicate, timeout=10):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(0.05)
    return False


def _write_log(path, lines):
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def _filter_layer(query="ERROR"):
    return {"id": "f1", "type": "FILTER", "enabled": True, "config": {"query": query}}


def _highlight_layer(query="ERROR"):
    return {"id": "h1", "type": "HIGHLIGHT", "enabled": True, "config": {"query": query}}


def test_empty_sync_during_indexing_does_not_emit_pipeline_finished(tmp_path, monkeypatch):
    gate = threading.Event()

    class GatedIndexingWorker(file_bridge_mod.IndexingWorker):
        def run(self):
            gate.wait(5)
            super().run()

    monkeypatch.setattr(file_bridge_mod, "IndexingWorker", GatedIndexingWorker)
    log = tmp_path / "app.log"
    _write_log(log, [f"line {i}" for i in range(5)])

    bridge = FileBridge()
    events = []

    def on_loaded(fid, raw):
        events.append(("fileLoaded", fid, json.loads(raw)["lineCount"]))

    def on_pipeline(fid, total, matches):
        events.append(("pipelineFinished", fid, total, matches))

    def on_status(fid, status, progress):
        events.append(("statusChanged", fid, status, progress))

    bridge.fileLoaded.connect(on_loaded)
    bridge.pipelineFinished.connect(on_pipeline)
    bridge.operationStatusChanged.connect(on_status)
    try:
        assert bridge.open_file("idx", str(log)) is True
        assert bridge._sessions["idx"].indexing is True

        # 模拟前端防抖后的空图层/空搜索同步与视觉层刷新
        assert bridge.sync_layers("idx", "[]", "") is True
        assert bridge.sync_decorations("idx", json.dumps([_highlight_layer()])) is True

        assert not any(e[0] in ("pipelineFinished", "statusChanged") for e in events), (
            "索引未完成前不得发出管线完成/ready 信号"
        )

        gate.set()
        assert _wait_until(lambda: any(e[0] == "fileLoaded" for e in events))
        assert _wait_until(lambda: any(e[0] == "pipelineFinished" for e in events))

        kinds = [e[0] for e in events]
        loaded_idx = kinds.index("fileLoaded")
        pipeline_idx = kinds.index("pipelineFinished")
        assert loaded_idx < pipeline_idx, "必须先 fileLoaded 再 pipelineFinished"
        assert events[loaded_idx][2] == 5
        pipeline_events = [e for e in events if e[0] == "pipelineFinished"]
        assert pipeline_events[0][2] == 5
    finally:
        gate.set()
        bridge.close_file("idx")


def test_filter_sync_during_indexing_applied_after_file_loaded(tmp_path, monkeypatch):
    gate = threading.Event()

    class GatedIndexingWorker(file_bridge_mod.IndexingWorker):
        def run(self):
            gate.wait(5)
            super().run()

    monkeypatch.setattr(file_bridge_mod, "IndexingWorker", GatedIndexingWorker)
    log = tmp_path / "filter.log"
    _write_log(log, ["ERROR one", "INFO two", "ERROR three", "INFO four", "ERROR five"])

    bridge = FileBridge()
    events = []
    started_event = threading.Event()

    def on_loaded(fid, raw):
        events.append(("fileLoaded", fid, json.loads(raw)["lineCount"]))

    def on_pipeline(fid, total, matches):
        events.append(("pipelineFinished", fid, total, matches))
        started_event.set()

    def on_started(fid, op):
        if fid == "idx-filter":
            events.append(("operationStarted", fid, op))

    bridge.fileLoaded.connect(on_loaded)
    bridge.pipelineFinished.connect(on_pipeline)
    bridge.operationStarted.connect(on_started)
    try:
        assert bridge.open_file("idx-filter", str(log)) is True
        assert bridge.sync_layers("idx-filter", json.dumps([_filter_layer()]), "") is True

        assert not any(e[0] == "pipelineFinished" for e in events)
        assert not any(
            e[0] == "operationStarted" and e[2] == "pipeline" for e in events
        ), "索引完成前不应启动管线 worker"

        gate.set()
        assert started_event.wait(10), "索引完成后应应用待处理过滤图层"

        kinds = [e[0] for e in events]
        loaded_idx = kinds.index("fileLoaded")
        pipeline_idx = kinds.index("pipelineFinished")
        assert loaded_idx < pipeline_idx
        assert events[loaded_idx][2] == 5
        pipeline_events = [e for e in events if e[0] == "pipelineFinished"]
        assert pipeline_events[0][2] == 3
        session = bridge._sessions["idx-filter"]
        assert list(session.visible_indices) == [0, 2, 4]
    finally:
        gate.set()
        bridge.close_file("idx-filter")
