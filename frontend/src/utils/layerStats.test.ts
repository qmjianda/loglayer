import { describe, expect, it } from 'vitest';
import { applyStatsFinished } from './layerStats';

describe('applyStatsFinished', () => {
  it('替换图层统计并移除已删除图层/清空搜索的陈旧条目', () => {
    const prev = {
      f1: {
        searchMatchCount: 3,
        layerStats: {
          l1: { count: 4, distribution: [1] },
          search: { count: 3, distribution: [1] },
        },
      },
      f2: { searchMatchCount: 1, layerStats: { keep: { count: 1, distribution: [1] } } },
    };
    const next = applyStatsFinished(prev, 'f1', {
      l1: { count: 2, distribution: [0.5] },
    });
    expect(next.f1?.layerStats).toEqual({ l1: { count: 2, distribution: [0.5] } });
    expect(next.f1?.searchMatchCount).toBe(3);
    expect(next.f2).toEqual(prev.f2);
  });

  it('文件尚无缓存时保留默认搜索计数且不共享传入 map', () => {
    const stats = { l1: { count: 1, distribution: [1] } };
    const next = applyStatsFinished({}, 'new', stats);
    expect(next.new?.searchMatchCount).toBe(0);
    expect(next.new?.layerStats).toEqual(stats);
    expect(next.new?.layerStats).not.toBe(stats);
  });
});
