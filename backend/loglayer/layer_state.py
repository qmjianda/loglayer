"""图层有效启用状态：沿 groupId 祖先链检查文件夹启停级联。"""

from __future__ import annotations

from typing import Any


def is_layer_effectively_enabled(layer: dict[str, Any], layers_by_id: dict[str, dict[str, Any]]) -> bool:
    """图层自身 enabled 且所有祖先文件夹 enabled 才视为有效启用。

    - 父节点缺失（孤儿）按自身 enabled 处理；
    - 祖先链路成环视为无效，避免脏数据死循环并防止错误生效。
    """
    if not isinstance(layer, dict) or not layer.get("enabled"):
        return False
    seen: set[str] = set()
    parent_id = layer.get("groupId")
    while parent_id:
        if parent_id in seen:
            return False
        seen.add(parent_id)
        parent = layers_by_id.get(parent_id)
        if parent is None:
            break
        if not parent.get("enabled"):
            return False
        parent_id = parent.get("groupId")
    return True


def effectively_enabled_layer_configs(layers: Any) -> list[dict[str, Any]]:
    """返回祖先链全部启用的图层配置列表（保持原始顺序）。"""
    if not isinstance(layers, list):
        return []
    by_id = {
        layer.get("id"): layer
        for layer in layers
        if isinstance(layer, dict) and layer.get("id")
    }
    return [
        layer
        for layer in layers
        if isinstance(layer, dict) and is_layer_effectively_enabled(layer, by_id)
    ]
