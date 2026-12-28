import { beforeEach, describe, expect, it } from 'vitest';
import { act, renderHook, waitFor } from '@testing-library/react';
import { useSearchHistory } from './useSearchHistory';

const STORAGE_KEY = 'loglayer_search_history';

beforeEach(() => {
  localStorage.clear();
});

function readStored(): unknown {
  return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null');
}

describe('useSearchHistory 持久化兼容', () => {
  it('旧版字符串数组迁移为带默认配置的对象', async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(['ERROR', 'WARN']));

    const { result } = renderHook(() => useSearchHistory());

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(2));
    expect(result.current.searchHistory[0]).toMatchObject({
      query: 'ERROR',
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    });
    expect(result.current.searchHistory[1]).toMatchObject({
      query: 'WARN',
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    });

    // 迁移结果写回，后续加载不再出现字符串条目
    const stored = readStored() as Array<{ query: string; config: unknown }>;
    expect(Array.isArray(stored)).toBe(true);
    expect(stored[0].query).toBe('ERROR');
    expect(stored[0].config).toEqual({
      regex: false,
      caseSensitive: false,
      wholeWord: false,
      includeHidden: false,
    });
  });

  it('缺失 config 的条目补齐默认配置', async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify([{ query: 'timeout', timestamp: 1 }]));

    const { result } = renderHook(() => useSearchHistory());

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(1));
    expect(result.current.searchHistory[0]).toMatchObject({
      query: 'timeout',
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    });
  });

  it('非数组或畸形 JSON 回退为空历史且不抛错', async () => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ query: 'ERROR' }));

    const { result } = renderHook(() => useSearchHistory());
    await waitFor(() => expect(result.current.searchHistory).toHaveLength(0));

    localStorage.setItem(STORAGE_KEY, '{not-json');
    const second = renderHook(() => useSearchHistory());
    await waitFor(() => expect(second.result.current.searchHistory).toHaveLength(0));
  });

  it('合法对象历史保持 query 与配置', async () => {
    const stored = [
      {
        query: 'ERROR.*',
        timestamp: 1700000000000,
        config: { regex: true, caseSensitive: true, wholeWord: true, includeHidden: false },
      },
    ];
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));

    const { result } = renderHook(() => useSearchHistory());

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(1));
    expect(result.current.searchHistory[0]).toEqual(stored[0]);
  });

  it('搜索折叠行选项随搜索历史保存，旧数据缺省为关闭', async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify([
        {
          query: 'INCLUDE',
          timestamp: 1700000000000,
          config: {
            regex: false,
            caseSensitive: false,
            wholeWord: false,
            includeHidden: true,
          },
        },
      ]),
    );
    const { result } = renderHook(() => useSearchHistory());
    await waitFor(() => expect(result.current.searchHistory).toHaveLength(1));
    expect(result.current.searchHistory[0].config.includeHidden).toBe(true);
  });

  it('历史条数设置非法时回退默认上限，新增历史不被截断为空', async () => {
    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 'abc' }));

    const { result } = renderHook(() => useSearchHistory());

    act(() => {
      result.current.addToHistory('ERROR', {
        regex: false,
        caseSensitive: false,
        wholeWord: false,
      });
    });

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(1));
    expect(result.current.searchHistory[0].query).toBe('ERROR');
  });

  it('加载历史时按设置上限截断并回写存储', async () => {
    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 3 }));
    const stored = Array.from({ length: 8 }, (_, i) => ({
      query: `q${i}`,
      timestamp: 1700000000000 + i,
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    }));
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));

    const { result } = renderHook(() => useSearchHistory());

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(3));
    expect(result.current.searchHistory.map((item) => item.query)).toEqual(['q0', 'q1', 'q2']);
    expect((readStored() as unknown[]).length).toBe(3);
  });

  it('修改设置上限后下一次新增立即按新上限截断', async () => {
    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 50 }));
    const stored = Array.from({ length: 20 }, (_, i) => ({
      query: `old${i}`,
      timestamp: 1700000000000 + i,
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    }));
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));

    const { result } = renderHook(() => useSearchHistory());
    await waitFor(() => expect(result.current.searchHistory).toHaveLength(20));

    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 5 }));
    act(() => {
      result.current.addToHistory('NEW', {
        regex: false,
        caseSensitive: false,
        wholeWord: false,
      });
    });

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(5));
    expect(result.current.searchHistory[0].query).toBe('NEW');
  });

  it('会话内降低上限后立即截断当前历史并写回存储', async () => {
    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 50 }));
    const stored = Array.from({ length: 8 }, (_, i) => ({
      query: `h${i}`,
      timestamp: 1700000000000 + i,
      config: { regex: false, caseSensitive: false, wholeWord: false, includeHidden: false },
    }));
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));

    const { result, rerender } = renderHook(() => useSearchHistory());
    await waitFor(() => expect(result.current.searchHistory).toHaveLength(8));

    localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 3 }));
    rerender();

    await waitFor(() => expect(result.current.searchHistory).toHaveLength(3));
    expect(result.current.searchHistory.map((item) => item.query)).toEqual(['h0', 'h1', 'h2']);
    expect((readStored() as unknown[]).length).toBe(3);
  });
});
