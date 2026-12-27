import type { LogLayer } from '../types';

/**
 * 判断图层是否"有效启用"（layer-interaction-redesign 文件夹级联）。
 * 需递归检查父文件夹 enabled：子图层 enabled 且所有祖先文件夹均 enabled 才算生效。
 * 用于前端渲染过滤（LogRow）与面板状态显示，保持"文件夹启停同步子层"语义一致。
 */
export function isLayerEffectivelyEnabled(
  layer: LogLayer,
  layersById: Map<string, LogLayer>,
): boolean {
  let current: LogLayer | undefined = layer;
  const visited = new Set<LogLayer>();
  let depth = 0;
  while (current) {
    // 与后端有效启用一致：任一层禁用/系统托管、祖先成环或深度超过 64 均视为无效。
    if (depth > 64 || !current.enabled || current.isSystemManaged) return false;
    if (!current.groupId) return true;
    const parent = layersById.get(current.groupId);
    if (!parent) return true;
    if (visited.has(current)) return false;
    visited.add(current);
    current = parent;
    depth += 1;
  }
  return true;
}

export function buildLayersById(layers: LogLayer[]): Map<string, LogLayer> {
  return new Map(layers.map((l) => [l.id, l]));
}
