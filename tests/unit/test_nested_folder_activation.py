"""嵌套文件夹启停级联与后端有效启用防御验收测试。"""

import json
import threading

from loglayer.bridge import FileBridge
from loglayer.layer_state import (
    effectively_enabled_layer_configs,
    is_layer_effectively_enabled,
)


def _folder(id_, enabled=True, group_id=None):
    layer = {
        "id": id_,
        "name": id_,
        "type": "FOLDER",
        "enabled": enabled,
        "config": {},
    }
    if group_id:
        layer["groupId"] = group_id
    return layer


def _layer(id_, type_, enabled=True, group_id=None, config=None):
    layer = {
        "id": id_,
        "name": id_,
        "type": type_,
        "enabled": enabled,
        "config": config or {},
    }
    if group_id:
        layer["groupId"] = group_id
    return layer


def _enabled_ids(layers):
    return [item["id"] for item in effectively_enabled_layer_configs(layers)]


def test_effective_enabled_respects_ancestor_chain_and_cycles():
    layers = [
        _folder("f1", True),
        _folder("f2", True, "f1"),
        _layer("l1", "FILTER", True, "f2"),
        _folder("off", False),
        _layer("l2", "FILTER", True, "off"),
    ]
    ids = set(_enabled_ids(layers))
    assert {"f1", "f2", "l1"} <= ids
    assert "l2" not in ids

    layers[0]["enabled"] = False
    assert _enabled_ids(layers) == []

    # 父节点缺失（孤儿）按自身 enabled 生效
    orphan = _layer("orphan", "FILTER", True, "ghost")
    assert _enabled_ids([orphan]) == ["orphan"]

    # 成环脏数据不得视为有效
    cyc = [_folder("a", True, "b"), _folder("b", True, "a"), _layer("c", "FILTER", True, "a")]
    by_id = {l["id"]: l for l in cyc}
    assert is_layer_effectively_enabled(cyc[0], by_id) is False
    assert is_layer_effectively_enabled(cyc[2], by_id) is False


def _open_and_wait(bridge, path, file_id="nested"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path))
    assert loaded.wait(10)
    session = bridge._sessions[file_id]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(10)
    return session


def test_sync_layers_skips_descendants_of_disabled_folder(bridge, tmp_path):
    path = tmp_path / "nested.log"
    path.write_text("ERROR one\nINFO two\n", encoding="utf-8")
    session = _open_and_wait(bridge, path)
    try:
        layers = [
            _folder("f1", False),
            _folder("f2", True, "f1"),
            _layer("l1", "FILTER", True, "f2", {"query": "ERROR"}),
            _layer("h1", "HIGHLIGHT", True, "f2", {"query": "ERROR"}),
        ]
        assert bridge.sync_layers("nested", json.dumps(layers), json.dumps({}))
        assert session.layer_instances == []
        assert session.rendering_instances == []

        # sync_decorations 独立入口同样应用祖先链检查
        assert bridge.sync_decorations("nested", json.dumps(layers))
        assert session.rendering_instances == []

        # 全部祖先启用时正常构建
        enabled_layers = [
            _folder("f1", True),
            _folder("f2", True, "f1"),
            _layer("l1", "FILTER", True, "f2", {"query": "ERROR"}),
            _layer("h1", "HIGHLIGHT", True, "f2", {"query": "ERROR"}),
        ]
        assert bridge.sync_layers("nested", json.dumps(enabled_layers), json.dumps({}))
        assert [inst.id for inst in session.layer_instances] == ["l1"]
        assert [inst.id for inst in session.rendering_instances] == ["h1"]
    finally:
        bridge.close_file("nested")
