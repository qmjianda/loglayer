import { describe, expect, it } from 'vitest';
import { EMPTY_LAYER_PLAN, buildLayerPlan } from './layerPlan';
import { LayerType } from '../types';
import type { LogLayer } from '../types';

const layer = (
  id: string,
  enabled: boolean,
  options: {
    groupId?: string;
    type?: LayerType;
    config?: Record<string, unknown>;
    system?: boolean;
  } = {},
): LogLayer => ({
  id,
  name: `层${id}`,
  type: options.type ?? LayerType.HIGHLIGHT,
  enabled,
  groupId: options.groupId,
  isSystemManaged: options.system,
  config: options.config ?? {},
});

describe('buildLayerPlan 图层计划', () => {
  it('排除禁用、系统托管与祖先文件夹禁用的图层', () => {
    const layers = [
      layer('folder-on', true, { type: LayerType.FOLDER }),
      layer('folder-off', false, { type: LayerType.FOLDER }),
      layer('enabled', true, { groupId: 'folder-on', config: { query: 'ERROR' } }),
      layer('disabled', false, { groupId: 'folder-on', config: { query: 'WARN' } }),
      layer('cascade-off', true, { groupId: 'folder-off', config: { query: 'INFO' } }),
      layer('system', true, { config: { query: 'DEBUG' }, system: true }),
    ];

    const plan = buildLayerPlan(layers);

    expect(plan.types).toEqual([LayerType.HIGHLIGHT]);
    expect(plan.configs).toEqual([{ query: 'ERROR' }]);
    expect(plan.signature).toBe(JSON.stringify([{ query: 'ERROR' }]));
  });

  it('空图层或全部禁用返回稳定的空计划', () => {
    expect(buildLayerPlan([])).toBe(EMPTY_LAYER_PLAN);
    expect(buildLayerPlan(undefined)).toBe(EMPTY_LAYER_PLAN);
    expect(buildLayerPlan([layer('off', false)])).toBe(EMPTY_LAYER_PLAN);
    expect(EMPTY_LAYER_PLAN.types).toEqual([]);
    expect(EMPTY_LAYER_PLAN.configs).toEqual([]);
  });

  it('配置不变时签名稳定，配置变化时签名变化', () => {
    const layers = [layer('a', true, { config: { query: 'ERROR', regex: true } })];
    const first = buildLayerPlan(layers);
    const second = buildLayerPlan(layers);

    expect(second.signature).toBe(first.signature);
    expect(second.configs).toEqual(first.configs);

    const changed = buildLayerPlan([
      layer('a', true, { config: { query: 'ERROR', regex: false } }),
    ]);
    expect(changed.signature).not.toBe(first.signature);
  });
});
