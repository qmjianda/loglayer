import { describe, expect, it } from 'vitest';
import { LayerType, type LogLayer } from '../types';
import { collectLayerSubtreeIds } from './layerTree';

const layer = (id: string, groupId?: string): LogLayer => ({
  id,
  name: id,
  type: groupId ? LayerType.FILTER : LayerType.FOLDER,
  enabled: true,
  groupId,
  config: {},
});

describe('collectLayerSubtreeIds', () => {
  it('递归收集任意深度后代并保留兄弟/顶层', () => {
    const layers = [layer('f1'), layer('f2', 'f1'), layer('l1', 'f2'), layer('top')];
    expect(collectLayerSubtreeIds(layers, 'f1')).toEqual(new Set(['f1', 'f2', 'l1']));
  });

  it('未知 id 只返回自身', () => {
    expect(collectLayerSubtreeIds([layer('top')], 'missing')).toEqual(new Set(['missing']));
  });

  it('groupId 成环时不挂起且包含可达节点', () => {
    const cyclic = [layer('a', 'b'), layer('b', 'a'), layer('c', 'b')];
    expect(collectLayerSubtreeIds(cyclic, 'a')).toEqual(new Set(['a', 'b', 'c']));
  });
});
