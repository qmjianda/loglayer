import { describe, expect, it } from 'vitest';
import { applyLineWindow, isCompleteLineWindow, mergeLineWindow } from './lineWindow';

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
