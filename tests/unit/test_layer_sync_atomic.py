"""图层配置同步校验与原子性验收测试（C2 非法 payload）。"""

import json
import threading

import pytest


def _open_and_wait(bridge, path, file_id="atomic"):
    loaded = threading.Event()

    def on_loaded(fid, *args):
        if fid == file_id:
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file(file_id, str(path))
        assert loaded.wait(10)
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(10)
        return session
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def _layer(id_, type_, enabled=True, config=None):
    return {
        "id": id_,
        "name": id_,
        "type": type_,
        "enabled": enabled,
        "config": config or {},
    }


def _wait_pipeline(session):
    worker = session.workers.get("pipeline")
    if worker:
        worker.wait(10)


@pytest.mark.parametrize(
    "bad_payload",
    [
        "{}",
        json.dumps([{"id": "bad", "name": "bad", "enabled": True, "config": {}}]),
        json.dumps([1, 2]),
        "null",
    ],
)
def test_sync_layers_rejects_invalid_payload_atomically(bridge, tmp_path, bad_payload):
    path = tmp_path / "atomic.log"
    path.write_text("ERROR one\nINFO two\n", encoding="utf-8")
    session = _open_and_wait(bridge, path)
    try:
        good = [_layer("l1", "FILTER", config={"query": "ERROR"})]
        assert bridge.sync_layers("atomic", json.dumps(good), json.dumps({}))
        _wait_pipeline(session)
        old_layers = list(session.layers)
        old_instances = [inst.id for inst in session.layer_instances]
        assert old_instances == ["l1"]

        assert bridge.sync_layers("atomic", bad_payload, json.dumps({})) is False

        assert session.layers == old_layers
        assert [inst.id for inst in session.layer_instances] == old_instances
    finally:
        bridge.close_file("atomic")


@pytest.mark.parametrize(
    "bad_payload",
    [
        "{}",
        json.dumps([{"id": "bad", "name": "bad", "enabled": True, "config": {}}]),
        json.dumps([1, 2]),
        "null",
    ],
)
def test_sync_decorations_rejects_invalid_payload_atomically(bridge, tmp_path, bad_payload):
    path = tmp_path / "atomic_deco.log"
    path.write_text("ERROR one\nINFO two\n", encoding="utf-8")
    session = _open_and_wait(bridge, path)
    try:
        good = [_layer("h1", "HIGHLIGHT", config={"query": "ERROR"})]
        assert bridge.sync_decorations("atomic", json.dumps(good))
        old_layers = list(session.layers)
        old_instances = [inst.id for inst in session.rendering_instances]
        assert old_instances == ["h1"]

        assert bridge.sync_decorations("atomic", bad_payload) is False

        assert session.layers == old_layers
        assert [inst.id for inst in session.rendering_instances] == old_instances
    finally:
        bridge.close_file("atomic")


@pytest.mark.parametrize(
    "bad_search",
    [
        '"abc"',
        "[]",
        "[1]",
        "123",
        "true",
        '{"query": 123}',
        '{"query": ["x"]}',
        '{"query": "ERROR", "regex": "yes"}',
        '{"query": "ERROR", "caseSensitive": 1}',
        '{"query": "ERROR", "wholeWord": "no"}',
        '{"query": "ERROR", "mode": "bogus"}',
        "{bad",
    ],
)
def test_sync_layers_rejects_invalid_search_payload_atomically(
    bridge, tmp_path, bad_search
):
    path = tmp_path / "search_atomic.log"
    path.write_text("ERROR one\nINFO two\n", encoding="utf-8")
    session = _open_and_wait(bridge, path, file_id="search-atomic")
    try:
        good_layers = [_layer("l1", "FILTER", config={"query": "ERROR"})]
        good_search = json.dumps(
            {
                "query": "ERROR",
                "regex": False,
                "caseSensitive": True,
                "wholeWord": False,
                "mode": "highlight",
            }
        )
        assert bridge.sync_layers("search-atomic", json.dumps(good_layers), good_search)
        _wait_pipeline(session)
        old_layers = list(session.layers)
        old_search = dict(session.search_config)
        old_instances = [inst.id for inst in session.layer_instances]

        assert bridge.sync_layers("search-atomic", json.dumps([]), bad_search) is False

        assert session.layers == old_layers
        assert session.search_config == old_search
        assert [inst.id for inst in session.layer_instances] == old_instances
    finally:
        bridge.close_file("search-atomic")
