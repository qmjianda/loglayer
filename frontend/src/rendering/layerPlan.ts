import { LayerType } from '../types';
import type { LogLayer } from '../types';
import { buildLayersById, isLayerEffectivelyEnabled } from '../utils/layerEnabled';
import { JSON_STRUCTURED_TYPE } from './jsonRenderer';

/** 一次构建、全行复用的图层渲染计划。 */
export interface LayerPlan {
  /** 有效图层的渲染器 type，顺序即渲染顺序 */
  types: string[];
  /** 与 types 一一对应的图层配置 */
  configs: unknown[];
  /** 预计算的配置签名，供渲染结果缓存使用 */
  signature: string;
}

const EMPTY_TYPES = Object.freeze([]) as unknown as string[];
const EMPTY_CONFIGS = Object.freeze([]) as unknown as unknown[];

export const EMPTY_LAYER_PLAN: LayerPlan = Object.freeze({
  types: EMPTY_TYPES,
  configs: EMPTY_CONFIGS,
  signature: '[]',
});

function jsonStructuredPlan(): LayerPlan {
  const configs = [{}];
  return {
    types: [JSON_STRUCTURED_TYPE],
    configs,
    signature: `${JSON.stringify(configs)}:json`,
  };
}

/**
 * 构建图层计划：过滤禁用/系统托管/祖先文件夹禁用的图层，
 * 并一次性序列化配置签名，避免每行重复建 Map 与 JSON.stringify。
 * jsonLines 为 true 时自动追加 JSON 结构化渲染器（仅作用可见行）。
 */
export function buildLayerPlan(layers: LogLayer[] | undefined, jsonLines = false): LayerPlan {
  if (!layers || layers.length === 0) {
    return jsonLines ? jsonStructuredPlan() : EMPTY_LAYER_PLAN;
  }

  const byId = buildLayersById(layers);
  // 文件夹只用于分组，没有渲染器，不进入计划
  const active = layers.filter(
    (layer) => layer.type !== LayerType.FOLDER && isLayerEffectivelyEnabled(layer, byId),
  );
  if (active.length === 0) return jsonLines ? jsonStructuredPlan() : EMPTY_LAYER_PLAN;

  const types = active.map((layer) => layer.type as string);
  const configs = active.map((layer) => layer.config);
  if (jsonLines) {
    types.push(JSON_STRUCTURED_TYPE);
    configs.push({});
  }
  return {
    types,
    configs,
    signature: JSON.stringify(configs) + (jsonLines ? ':json' : ''),
  };
}
