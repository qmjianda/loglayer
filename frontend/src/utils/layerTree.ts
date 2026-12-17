import type { LogLayer } from '../types';

/** 收集图层自身及任意深度后代 id；Set 防环，未知 id 返回仅含自身。 */
export function collectLayerSubtreeIds(layers: LogLayer[], rootId: string): Set<string> {
  const ids = new Set<string>([rootId]);
  let expanded = true;
  while (expanded) {
    expanded = false;
    for (const layer of layers) {
      if (layer.groupId && ids.has(layer.groupId) && !ids.has(layer.id)) {
        ids.add(layer.id);
        expanded = true;
      }
    }
  }
  return ids;
}
