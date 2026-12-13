import { afterEach, describe, expect, it, vi } from 'vitest';
import { buildMatcher, renderLayers } from './registry';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('匹配正则缓存', () => {
  it('相同 query 与匹配配置复用同一 RegExp', () => {
    const config = { regex: false, caseSensitive: false, wholeWord: false };

    const first = buildMatcher('ERROR', config, true);
    const second = buildMatcher('ERROR', { ...config }, true);

    expect(second).toBe(first);
  });

  it('query 或匹配开关变化时不复用', () => {
    const base = { regex: false, caseSensitive: false, wholeWord: false };

    expect(buildMatcher('ERROR', base, true)).not.toBe(buildMatcher('WARN', base, true));
    expect(buildMatcher('ERROR', base, true)).not.toBe(
      buildMatcher('ERROR', { ...base, caseSensitive: true }, true),
    );
    expect(buildMatcher('ERROR', base, true)).not.toBe(
      buildMatcher('ERROR', { ...base, wholeWord: true }, true),
    );
  });

  it('renderLayers 使用预计算签名，不再序列化 configs', () => {
    const stringify = vi.spyOn(JSON, 'stringify');

    renderLayers([], 'line', [], 'precomputed-signature');

    expect(stringify).not.toHaveBeenCalled();
  });
});
