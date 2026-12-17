import { LayerType, type LayerRegistryEntry, type LogLayer } from '../types';

export const QUICK_LEVEL_LAYER_ID = 'quick-level-filter';
export const QUICK_LEVEL_ORDER = ['FATAL', 'ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE'] as const;

export function isQuickLevelLayer(layer: LogLayer): boolean {
  return layer.id === QUICK_LEVEL_LAYER_ID && layer.type === LayerType.LEVEL;
}

export function getQuickLevels(layers: LogLayer[]): string[] {
  const layer = layers.find(isQuickLevelLayer);
  if (!layer?.enabled) return [];
  return Array.isArray(layer.config?.levels) ? layer.config.levels : [];
}

const BUILTIN_FILTER_TYPES = new Set<LayerType>([
  LayerType.FILTER,
  LayerType.JSON_FIELD,
  LayerType.LEVEL,
  LayerType.RANGE,
  LayerType.TIME_RANGE,
  LayerType.TIME_RANGE_FILTER,
  LayerType.RELATIVE_TIME_FILTER,
  LayerType.TRANSFORM,
]);

export function isFilteringLayer(
  layer: LogLayer,
  registry: Record<string, LayerRegistryEntry> = {},
): boolean {
  if (!layer.enabled || layer.type === LayerType.FOLDER) return false;
  if (BUILTIN_FILTER_TYPES.has(layer.type as LayerType)) return true;
  // 插件类型按 registry 分类识别；未加载 registry 时安全回退为不展示。
  const category = registry[layer.type]?.category;
  return category === 'filtering' || category === 'transform';
}
