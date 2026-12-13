import { beforeEach, describe, expect, it, vi } from 'vitest';
import { STORAGE_KEYS, readJson, writeJson } from './storage';

beforeEach(() => {
  localStorage.clear();
});

describe('storage 持久化边界工具', () => {
  it('STORAGE_KEYS 中每个 key 唯一（防止不同模块共用同名 key）', () => {
    const values = Object.values(STORAGE_KEYS);
    expect(new Set(values).size).toBe(values.length);
  });

  it('缺失 key 返回 fallback', () => {
    expect(readJson(STORAGE_KEYS.recentFiles, () => ['x'], ['fallback'])).toEqual(['fallback']);
  });

  it('非法 JSON 返回 fallback，不抛错', () => {
    localStorage.setItem(STORAGE_KEYS.recentFiles, '{not-json');
    expect(readJson(STORAGE_KEYS.recentFiles, () => ['x'], ['fallback'])).toEqual(['fallback']);
  });

  it('normalize 接收解析后的 unknown 原始值', () => {
    localStorage.setItem(STORAGE_KEYS.recentFiles, JSON.stringify({ items: [1, 2] }));
    const result = readJson(
      STORAGE_KEYS.recentFiles,
      (raw) => (Array.isArray((raw as { items?: unknown }).items) ? ['ok'] : ['bad']),
      ['fallback'],
    );
    expect(result).toEqual(['ok']);
  });

  it('normalize 抛错时返回 fallback', () => {
    localStorage.setItem(STORAGE_KEYS.recentFiles, JSON.stringify({}));
    const result = readJson(
      STORAGE_KEYS.recentFiles,
      () => {
        throw new Error('normalize failed');
      },
      ['fallback'],
    );
    expect(result).toEqual(['fallback']);
  });

  it('写入后可读回', () => {
    writeJson(STORAGE_KEYS.recentFiles, [{ path: '/a.log' }]);
    expect(JSON.parse(localStorage.getItem(STORAGE_KEYS.recentFiles) ?? 'null')).toEqual([
      { path: '/a.log' },
    ]);
  });

  it('存储读取抛错时返回 fallback', () => {
    const spy = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('storage denied');
    });
    try {
      expect(readJson(STORAGE_KEYS.recentFiles, () => ['x'], ['fallback'])).toEqual(['fallback']);
    } finally {
      spy.mockRestore();
    }
  });
});
