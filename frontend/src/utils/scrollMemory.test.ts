import { beforeEach, describe, expect, it } from 'vitest';
import { clearScrollMemory, readScrollPosition, rememberScrollPosition } from './scrollMemory';

beforeEach(() => {
  clearScrollMemory();
});

describe('scrollMemory 滚动位置记忆', () => {
  it('记录后可读取，未记录返回 undefined', () => {
    rememberScrollPosition('file-a', 120);
    expect(readScrollPosition('file-a')).toBe(120);
    expect(readScrollPosition('missing')).toBeUndefined();
  });

  it('重复写入同一 key 刷新最近使用顺序', () => {
    for (let i = 0; i < 256; i += 1) {
      rememberScrollPosition(`k${i}`, i);
    }
    rememberScrollPosition('k0', 999);
    rememberScrollPosition('k256', 256);

    expect(readScrollPosition('k0')).toBe(999);
    expect(readScrollPosition('k1')).toBeUndefined();
    expect(readScrollPosition('k256')).toBe(256);
  });

  it('最多保留 256 个 key', () => {
    for (let i = 0; i < 300; i += 1) {
      rememberScrollPosition(`k${i}`, i);
    }
    expect(readScrollPosition('k0')).toBeUndefined();
    expect(readScrollPosition('k43')).toBeUndefined();
    expect(readScrollPosition('k44')).toBe(44);
    expect(readScrollPosition('k299')).toBe(299);
  });
});
