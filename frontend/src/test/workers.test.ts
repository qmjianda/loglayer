import { describe, expect, it } from 'vitest';
import { resolveMaxWorkers } from './workers';

describe('resolveMaxWorkers', () => {
  it('CI 固定 4，保持 runner 稳定性', () => {
    expect(resolveMaxWorkers(true, 16)).toBe(4);
    expect(resolveMaxWorkers(true, 2)).toBe(4);
  });

  it('本地 16 核封顶 12', () => {
    expect(resolveMaxWorkers(false, 16)).toBe(12);
  });

  it('本地 8 核使用 8', () => {
    expect(resolveMaxWorkers(false, 8)).toBe(8);
  });

  it('低核机器保底 4', () => {
    expect(resolveMaxWorkers(false, 2)).toBe(4);
    expect(resolveMaxWorkers(false, 1)).toBe(4);
  });

  it('非法 CPU 数保底 4', () => {
    expect(resolveMaxWorkers(false, 0)).toBe(4);
    expect(resolveMaxWorkers(false, -1)).toBe(4);
    expect(resolveMaxWorkers(false, Number.NaN)).toBe(4);
  });
});
