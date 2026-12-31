import { describe, expect, it } from 'vitest';
import {
  applyGapLineWindow,
  applyLineWindow,
  isCompleteLineWindow,
  mergeLineWindow,
} from './lineWindow';

interface Line {
  content: string;
}

const line = (content: string): Line => ({ content });

describe('mergeLineWindow', () => {
  it('按 start 偏移写入并跳过 null，保留已有键', () => {
    const prev = new Map<number, Line>([[10, line('old')]]);

    const next = mergeLineWindow(prev, [line('a'), null, line('c')], 5);

    expect(next).not.toBe(prev);
    expect(next.get(5)).toEqual(line('a'));
    expect(next.has(6)).toBe(false);
    expect(next.get(7)).toEqual(line('c'));
    expect(next.get(10)).toEqual(line('old'));
  });
});

describe('applyLineWindow', () => {
  it('超过上限时删除远离中心的键', () => {
    const prev = new Map<number, Line>();
    for (let i = 0; i < 10; i++) {
      prev.set(i, line(`l${i}`));
    }

    const next = applyLineWindow(prev, [line('center')], 50, 50, 5, 10);

    expect(next.has(50)).toBe(true);
    expect(next.size).toBe(1);
  });

  it('未超过上限时不裁剪', () => {
    const prev = new Map<number, Line>([[0, line('a')]]);

    const next = applyLineWindow(prev, [line('b')], 1, 1, 100, 10);

    expect([...next.keys()].sort((a, b) => a - b)).toEqual([0, 1]);
  });
});

describe('isCompleteLineWindow', () => {
  it('长度匹配且无 null 为完整', () => {
    expect(isCompleteLineWindow([line('a'), line('b')], 2)).toBe(true);
  });

  it('短包或含 null 为不完整', () => {
    expect(isCompleteLineWindow([line('a')], 2)).toBe(false);
    expect(isCompleteLineWindow([line('a'), null], 2)).toBe(false);
  });
});

describe('applyGapLineWindow（缺口合并与引用稳定）', () => {
  const row = (content: string) => ({ content });

  it('空区间/空响应/全 null 返回同一 Map 引用且无写入', () => {
    const prev = new Map<number, Line>([[0, line('a')]]);
    const empty = applyGapLineWindow(prev, [line('b')], 5, 5, new Set(), 5, 100, 10);
    expect(empty.rows).toBe(prev);
    expect(empty.writtenKeys).toEqual([]);
    expect(empty.evictedKeys).toEqual([]);

    const noLines = applyGapLineWindow(prev, [], 0, 1, new Set(), 0, 100, 10);
    expect(noLines.rows).toBe(prev);
    expect(noLines.writtenKeys).toEqual([]);

    const allNull = applyGapLineWindow(prev, [null, null], 0, 2, new Set(), 1, 100, 10);
    expect(allNull.rows).toBe(prev);
    expect(allNull.writtenKeys).toEqual([]);
    expect(allNull.evictedKeys).toEqual([]);
  });

  it('写入缺失键并返回 writtenKeys，保留未请求键引用', () => {
    const prev = new Map<number, Line>([
      [0, line('old0')],
      [10, line('old10')],
    ]);
    const a = line('a');
    const b = line('b');
    const result = applyGapLineWindow(prev, [a, null, b], 1, 4, new Set(), 2, 100, 10);
    expect(result.rows).not.toBe(prev);
    expect(result.rows.get(1)).toBe(a);
    expect(result.rows.has(2)).toBe(false);
    expect(result.rows.get(3)).toBe(b);
    expect(result.writtenKeys).toEqual([1, 3]);
    expect(result.rows.get(0)).toBe(prev.get(0));
    expect(result.rows.get(10)).toBe(prev.get(10));
    expect(prev.size).toBe(2);
  });

  it('已有有效键保留原对象引用不覆盖，即使响应含同键', () => {
    const prev = new Map<number, Line>([[0, line('valid0')]]);
    const replacement = line('new0');
    const new1 = line('new1');
    const result = applyGapLineWindow(prev, [replacement, new1], 0, 2, new Set(), 0, 100, 10);
    expect(result.rows.get(0)).toBe(prev.get(0));
    expect(result.rows.get(1)).toBe(new1);
    expect(result.writtenKeys).toEqual([1]);
  });

  it('stale 键必须替换并记录 writtenKeys', () => {
    const prev = new Map<number, Line>([
      [0, line('stale0')],
      [1, line('stale1')],
    ]);
    const stale = new Set([0, 1]);
    const replacement0 = line('fresh0');
    const replacement1 = line('fresh1');
    const result = applyGapLineWindow(prev, [replacement0, replacement1], 0, 2, stale, 0, 100, 10);
    expect(result.rows.get(0)).toBe(replacement0);
    expect(result.rows.get(1)).toBe(replacement1);
    expect(result.writtenKeys).toEqual([0, 1]);
    // 纯函数不修改输入 stale
    expect([...stale]).toEqual([0, 1]);
  });

  it('null 保留 stale 占位且不写入、不计数', () => {
    const prev = new Map<number, Line>([[0, line('stale')]]);
    const stale = new Set([0]);
    const result = applyGapLineWindow(prev, [null, line('b')], 0, 2, stale, 1, 100, 10);
    expect(result.rows.get(0)).toBe(prev.get(0));
    expect(result.rows.get(1)?.content).toBe('b');
    expect(result.writtenKeys).toEqual([1]);
  });

  it('请求区间外多余行被忽略', () => {
    const prev = new Map<number, Line>();
    const a = line('a');
    const extra = line('extra');
    const result = applyGapLineWindow(prev, [a, extra], 0, 1, new Set(), 0, 100, 10);
    expect(result.rows.get(0)).toBe(a);
    expect(result.rows.has(1)).toBe(false);
    expect(result.writtenKeys).toEqual([0]);
  });

  it('字段对象原样保留（segments/rowStyle/折叠占位等逐字段一致）', () => {
    const prev = new Map<number, unknown>();
    const rows = [
      { kind: 'fold_placeholder', runStart: 0, runLen: 3 },
      { kind: 'line', index: 2, content: '', segments: [], visualIndex: null, hidden: true },
      {
        kind: 'line',
        index: 3,
        content: 'x',
        segments: [{ start: 0, end: 1, styleToken: 'h' }],
        rowStyle: { backgroundToken: 'bg' },
        visualIndex: 1,
        hidden: false,
      },
    ];
    const result = applyGapLineWindow(prev, rows, 0, 3, new Set(), 1, 100, 10);
    expect(result.rows.get(0)).toBe(rows[0]);
    expect(result.rows.get(1)).toBe(rows[1]);
    expect(result.rows.get(2)).toBe(rows[2]);
    expect(result.writtenKeys).toEqual([0, 1, 2]);
  });

  it('超过上限按请求中心裁剪并返回 evictedKeys（与 applyLineWindow 规则一致）', () => {
    const prev = new Map<number, Line>();
    for (let i = 0; i < 5; i++) prev.set(i, line(`old${i}`));
    const center = 10;
    const added = line('added');
    // prev size 5 + 1 = 6 > maxCached 5；距离中心 10 超过 clearDistance 6 的 0..3 被删除，4(距离6)与10保留
    const result = applyGapLineWindow(prev, [added], 10, 11, new Set(), center, 5, 6);
    expect(result.rows.has(10)).toBe(true);
    expect(result.rows.get(4)).toBe(prev.get(4));
    expect(result.rows.has(0)).toBe(false);
    expect(result.rows.has(1)).toBe(false);
    expect(result.rows.has(2)).toBe(false);
    expect(result.rows.has(3)).toBe(false);
    expect(result.writtenKeys).toEqual([10]);
    expect(result.evictedKeys.sort((a, b) => a - b)).toEqual([0, 1, 2, 3]);
  });

  it('无 stale 且无同键重叠时与 mergeLineWindow 键值一致', () => {
    const prev = new Map<number, Line>([[20, line('existing')]]);
    const incoming = [line('a'), null, line('c')];
    const old = mergeLineWindow(prev, incoming, 5);
    const next = applyGapLineWindow(prev, incoming, 5, 8, new Set(), 5, 1000, 100);
    expect([...next.rows.keys()].sort((a, b) => a - b)).toEqual(
      [...old.keys()].sort((a, b) => a - b),
    );
    for (const key of old.keys()) {
      expect(next.rows.get(key)).toEqual(old.get(key));
    }
  });
});
