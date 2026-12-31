import { describe, it, expect } from 'vitest';
import { computePrefetchRange, computeValidMissingRanges, subtractRanges } from './prefetchRange';

/**
 * 验收测试：覆盖 openspec/changes/fix-scroll-empty-screen/specs/preload-optimization/spec.md
 * 「预加载 buffer 充足 / 静态对称预取」场景。
 *
 * 契约：返回「可视区 ± M」且 clamp 到 [0, totalLines) 的连续区间 { start, end }。
 */
describe('computePrefetchRange（preload-optimization 契约）', () => {
  it('中部正常：返回可视区前后各 M 行的区间', () => {
    // topVisibleLine=500, visibleRows=20, M=100, totalLines=1000
    // start = 500-100 = 400；end = 500+20+100 = 620
    expect(computePrefetchRange(500, 20, 100, 1000)).toEqual({ start: 400, end: 620 });
  });

  it('顶部越界：start clamp 到 0', () => {
    // topVisibleLine=10, M=100 → 10-100 < 0 → start=0
    expect(computePrefetchRange(10, 20, 100, 1000)).toEqual({ start: 0, end: 130 });
  });

  it('底部越界：end clamp 到 totalLines', () => {
    // topVisibleLine=980, visibleRows=20, M=100 → 980+20+100=1100 > 1000 → end=1000
    expect(computePrefetchRange(980, 20, 100, 1000)).toEqual({ start: 880, end: 1000 });
  });

  it('小文件全量覆盖：整个文件都在预取区间内', () => {
    // totalLines=10 小于可视区±M，直接全量 [0, 10)
    expect(computePrefetchRange(0, 5, 100, 10)).toEqual({ start: 0, end: 10 });
  });

  it('空文件：返回空区间', () => {
    expect(computePrefetchRange(0, 20, 100, 0)).toEqual({ start: 0, end: 0 });
  });

  it('M=0：仅可视区，不预取', () => {
    expect(computePrefetchRange(500, 20, 0, 1000)).toEqual({ start: 500, end: 520 });
  });
});

describe('computeValidMissingRanges（有效版本缓存缺口）', () => {
  const rowsOf = (keys: number[]) => new Map(keys.map((key) => [key, `row-${key}`]));

  it('全部有效命中返回空', () => {
    expect(computeValidMissingRanges(rowsOf([0, 1, 2, 3, 4]), new Set(), 0, 5)).toEqual([]);
  });

  it('空缓存返回整个非空范围', () => {
    expect(computeValidMissingRanges(new Map(), new Set(), 10, 15)).toEqual([
      { start: 10, end: 15 },
    ]);
  });

  it('stale 键视为缺失，产生连续缺口', () => {
    const rows = rowsOf([0, 1, 2, 3, 4, 5]);
    expect(computeValidMissingRanges(rows, new Set([1, 2, 4]), 0, 6)).toEqual([
      { start: 1, end: 3 },
      { start: 4, end: 5 },
    ]);
  });

  it('全部 stale 等价空缓存', () => {
    const rows = rowsOf([0, 1, 2]);
    expect(computeValidMissingRanges(rows, new Set([0, 1, 2]), 0, 3)).toEqual([
      { start: 0, end: 3 },
    ]);
  });

  it('范围内空/起止相等/start>end 返回空', () => {
    expect(computeValidMissingRanges(rowsOf([0]), new Set(), 5, 5)).toEqual([]);
    expect(computeValidMissingRanges(rowsOf([0]), new Set(), 9, 5)).toEqual([]);
  });

  it('负 start/负 end 在非负域裁剪', () => {
    expect(computeValidMissingRanges(rowsOf([0]), new Set(), -5, 3)).toEqual([
      { start: 1, end: 3 },
    ]);
    expect(computeValidMissingRanges(rowsOf([0]), new Set(), 2, -3)).toEqual([]);
  });

  it('范围外 stale 键与缓存键不影响范围内缺口', () => {
    const rows = rowsOf([0, 1, 5, 6]);
    // 范围 [1,4)：1 有效；范围外 5/6、stale 9 不参与
    expect(computeValidMissingRanges(rows, new Set([9, 5]), 1, 4)).toEqual([{ start: 2, end: 4 }]);
  });

  it('不修改输入 Map/Set', () => {
    const rows = rowsOf([0, 2]);
    const stale = new Set([2, 9]);
    computeValidMissingRanges(rows, stale, 0, 4);
    expect([...rows.keys()]).toEqual([0, 2]);
    expect([...stale]).toEqual([2, 9]);
  });
});

describe('subtractRanges（在途区间扣减）', () => {
  it('无 blocked 时规范化并合并相邻/重叠区间', () => {
    expect(
      subtractRanges(
        [
          { start: 4, end: 8 },
          { start: 0, end: 2 },
          { start: 2, end: 4 },
        ],
        [],
      ),
    ).toEqual([{ start: 0, end: 8 }]);
    expect(
      subtractRanges(
        [
          { start: 0, end: 5 },
          { start: 2, end: 6 },
        ],
        [],
      ),
    ).toEqual([{ start: 0, end: 6 }]);
  });

  it('精确扣减多段 blocked', () => {
    expect(
      subtractRanges(
        [{ start: 0, end: 10 }],
        [
          { start: 2, end: 4 },
          { start: 6, end: 8 },
        ],
      ),
    ).toEqual([
      { start: 0, end: 2 },
      { start: 4, end: 6 },
      { start: 8, end: 10 },
    ]);
  });

  it('部分重叠只保留余量（含头部/尾部）', () => {
    expect(subtractRanges([{ start: 0, end: 10 }], [{ start: 5, end: 15 }])).toEqual([
      { start: 0, end: 5 },
    ]);
    expect(subtractRanges([{ start: 0, end: 10 }], [{ start: -5, end: 3 }])).toEqual([
      { start: 3, end: 10 },
    ]);
    expect(subtractRanges([{ start: 150, end: 250 }], [{ start: 100, end: 200 }])).toEqual([
      { start: 200, end: 250 },
    ]);
  });

  it('blocked 完全覆盖返回空', () => {
    expect(subtractRanges([{ start: 0, end: 10 }], [{ start: 0, end: 10 }])).toEqual([]);
    expect(subtractRanges([{ start: 2, end: 5 }], [{ start: 0, end: 10 }])).toEqual([]);
  });

  it('空输入/无效区间/负值裁剪', () => {
    expect(subtractRanges([], [{ start: 0, end: 5 }])).toEqual([]);
    expect(
      subtractRanges(
        [
          { start: 4, end: 4 },
          { start: 6, end: 2 },
        ],
        [],
      ),
    ).toEqual([]);
    expect(subtractRanges([{ start: -3, end: 2 }], [])).toEqual([{ start: 0, end: 2 }]);
    expect(subtractRanges([{ start: 0, end: 4 }], [{ start: 2, end: 2 }])).toEqual([
      { start: 0, end: 4 },
    ]);
  });

  it('乱序/重叠 blocked 与多区间输出仍升序不重叠', () => {
    expect(
      subtractRanges(
        [
          { start: 5, end: 20 },
          { start: 0, end: 10 },
        ],
        [
          { start: 8, end: 12 },
          { start: 2, end: 6 },
          { start: 14, end: 16 },
        ],
      ),
    ).toEqual([
      { start: 0, end: 2 },
      { start: 6, end: 8 },
      { start: 12, end: 14 },
      { start: 16, end: 20 },
    ]);
  });

  it('结果与离散集合差集一致且不修改输入', () => {
    const ranges = [
      { start: 0, end: 6 },
      { start: 4, end: 10 },
    ];
    const blocked = [
      { start: 2, end: 3 },
      { start: 7, end: 8 },
      { start: 9, end: 12 },
    ];
    const result = subtractRanges(ranges, blocked);
    const expand = (list: Array<{ start: number; end: number }>) =>
      list.flatMap((r) => Array.from({ length: r.end - r.start }, (_, i) => r.start + i));
    const expected = [...new Set(expand(ranges))].filter((v) => !expand(blocked).includes(v));
    expect(expand(result).sort((a, b) => a - b)).toEqual(expected.sort((a, b) => a - b));
    for (let i = 1; i < result.length; i++) {
      expect(result[i - 1].end).toBeLessThan(result[i].start);
    }
    expect(ranges).toEqual([
      { start: 0, end: 6 },
      { start: 4, end: 10 },
    ]);
    expect(blocked).toEqual([
      { start: 2, end: 3 },
      { start: 7, end: 8 },
      { start: 9, end: 12 },
    ]);
  });
});
