/**
 * useSearch 数据层配置防抖验收测试（layer-interaction-redesign 阶段 4）
 *
 * 追溯 spec: layer-interaction → "配置生效策略"
 * - 数据层（FILTER/TRANSFORM）配置输入防抖 ~400ms 后触发后端 syncAll 重算
 * - 快速连续变更只触发最后一次（防抖语义）
 * - 视觉层配置变更同样经防抖但前端渲染本地即时（syncAll 仅是元数据同步）
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useSearch, LAYER_SYNC_DEBOUNCE_MS } from './useSearch';
import { SEARCH_DEBOUNCE_MS } from './useDebouncedValue';

vi.mock('../bridge_client', () => ({
  syncAll: vi.fn(),
  getSearchMatchPhysical: vi.fn(),
  getNearestSearchRankAtPhysical: vi.fn(),
}));

import { syncAll, getSearchMatchPhysical, getNearestSearchRankAtPhysical } from '../bridge_client';
import { useSearchStore } from '../store/searchStore';
import { LayerType } from '../types';
import type { LogLayer } from '../types';

const mockSyncAll = syncAll as ReturnType<typeof vi.fn>;
const mockGetSearchMatchIndex = getSearchMatchPhysical as ReturnType<typeof vi.fn>;
const mockGetNearestSearchRank = getNearestSearchRankAtPhysical as ReturnType<typeof vi.fn>;

const baseProps = () => ({
  activeFileId: 'f1',
  activePanelId: 'p1',
  layers: [] as LogLayer[],
  layersFunctionalHash: 'hash-v1',
  lineCount: 100,
  searchMatchCount: 0,
  setProcessedCache: vi.fn(),
});

describe('useSearch 数据层配置防抖（配置生效策略）', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    localStorage.clear();
    mockSyncAll.mockClear();
    useSearchStore.getState().ensureTab('p1');
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('图层配置变化后经防抖窗口才触发 syncAll', () => {
    const { rerender } = renderHook((p) => useSearch(p), { initialProps: baseProps() });

    // 变更 layersFunctionalHash（模拟数据层配置输入）
    rerender({ ...baseProps(), layersFunctionalHash: 'hash-v2' });

    expect(mockSyncAll).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(LAYER_SYNC_DEBOUNCE_MS);
    });
    expect(mockSyncAll).toHaveBeenCalledTimes(1);
  });

  it('防抖窗口内连续多次变更只触发一次 syncAll（最后一次）', () => {
    const { rerender } = renderHook((p) => useSearch(p), { initialProps: baseProps() });

    rerender({ ...baseProps(), layersFunctionalHash: 'hash-v2' });
    act(() => {
      vi.advanceTimersByTime(100);
    });
    rerender({ ...baseProps(), layersFunctionalHash: 'hash-v3' });
    act(() => {
      vi.advanceTimersByTime(100);
    });
    rerender({ ...baseProps(), layersFunctionalHash: 'hash-v4' });

    expect(mockSyncAll).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(LAYER_SYNC_DEBOUNCE_MS);
    });
    expect(mockSyncAll).toHaveBeenCalledTimes(1);
  });

  it('syncAll 携带当前图层数据调用', () => {
    const layers: LogLayer[] = [
      {
        id: 'l1',
        name: '错误过滤',
        type: LayerType.FILTER,
        enabled: true,
        config: { query: 'ERROR' },
      },
    ];
    const { rerender } = renderHook((p) => useSearch(p), {
      initialProps: baseProps(),
    });

    rerender({ ...baseProps(), layers, layersFunctionalHash: 'hash-v2' });
    act(() => {
      vi.advanceTimersByTime(LAYER_SYNC_DEBOUNCE_MS);
    });

    expect(mockSyncAll).toHaveBeenCalledWith('f1', layers, null, expect.any(AbortSignal));
  });

  it('syncAll 搜索载荷透传整词与过滤模式（spec: per-tab-search / find-widget-per-panel）', () => {
    renderHook((p) => useSearch(p), { initialProps: baseProps() });

    act(() => {
      useSearchStore.getState().setQuery('p1', 'ERROR');
      useSearchStore.getState().setConfig('p1', { wholeWord: true, mode: 'filter' });
    });

    // 搜索词防抖 → 触发 effect 更新 debouncedQuery
    act(() => {
      vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    });
    // 数据层同步防抖 → 触发 syncAll
    act(() => {
      vi.advanceTimersByTime(LAYER_SYNC_DEBOUNCE_MS);
    });

    expect(mockSyncAll).toHaveBeenCalledWith(
      'f1',
      [],
      {
        query: 'ERROR',
        regex: false,
        caseSensitive: false,
        wholeWord: true,
        mode: 'filter',
        includeHidden: false,
      },
      expect.any(AbortSignal),
    );
  });
  it('搜索折叠行配置默认关闭、透传 includeHidden 且变更时重置当前匹配', () => {
    renderHook((p) => useSearch(p), { initialProps: baseProps() });
    expect(useSearchStore.getState().tabs.p1.config.includeHidden).toBe(false);

    act(() => {
      useSearchStore.getState().setQuery('p1', 'ERROR');
      useSearchStore.getState().setCurrentMatch('p1', 2, 20);
    });
    act(() => {
      useSearchStore.getState().setConfig('p1', { includeHidden: true });
    });
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
    expect(useSearchStore.getState().tabs.p1.config.includeHidden).toBe(true);

    act(() => {
      vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS);
    });
    act(() => {
      vi.advanceTimersByTime(LAYER_SYNC_DEBOUNCE_MS);
    });
    expect(mockSyncAll).toHaveBeenCalledWith(
      'f1',
      [],
      expect.objectContaining({ query: 'ERROR', includeHidden: true }),
      expect.any(AbortSignal),
    );
  });

  it('新搜索在 matchCount 尚未提交时仍请求第一条匹配', async () => {
    mockGetSearchMatchIndex.mockResolvedValue(7);
    const { result } = renderHook((p) => useSearch(p), {
      initialProps: { ...baseProps(), searchMatchCount: 0 },
    });

    act(() => {
      useSearchStore.getState().setQuery('p1', 'ERROR');
    });

    let index = -1;
    await act(async () => {
      index = await result.current.findNextSearchMatch('next');
    });

    expect(mockGetSearchMatchIndex).toHaveBeenCalledWith('f1', 0);
    expect(index).toBe(7);
    expect(result.current.currentMatchRank).toBe(0);
  });
  it('同一查询修改搜索配置重置当前匹配并按新配置同步', () => {
    vi.useFakeTimers();
    try {
      const { result } = renderHook((p) => useSearch(p), {
        initialProps: { ...baseProps(), searchMatchCount: 100 },
      });
      act(() => {
        useSearchStore.getState().setQuery('p1', 'ERROR');
        vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS + LAYER_SYNC_DEBOUNCE_MS);
        useSearchStore.getState().setCurrentMatch('p1', 90, 900);
      });
      expect(result.current.currentMatchRank).toBe(90);
      expect(result.current.currentMatchNumber).toBe(91);

      mockSyncAll.mockClear();
      act(() => {
        result.current.setSearchConfig((prev) => ({ ...prev, caseSensitive: true }));
      });
      expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
      expect(useSearchStore.getState().tabs.p1.currentMatchIndex).toBe(-1);
      expect(result.current.currentMatchNumber).toBe(0);

      act(() => {
        vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS + LAYER_SYNC_DEBOUNCE_MS);
      });
      expect(mockSyncAll).toHaveBeenCalledWith(
        'f1',
        [],
        expect.objectContaining({ query: 'ERROR', caseSensitive: true }),
        expect.any(AbortSignal),
      );
    } finally {
      vi.useRealTimers();
    }
  });

  it('匹配总数收缩使当前 rank 越界时重置当前匹配', () => {
    const { result, rerender } = renderHook((p) => useSearch(p), {
      initialProps: { ...baseProps(), searchMatchCount: 100 },
    });
    act(() => {
      useSearchStore.getState().setQuery('p1', 'ERROR');
      useSearchStore.getState().setCurrentMatch('p1', 90, 900);
    });
    expect(result.current.currentMatchRank).toBe(90);

    rerender({ ...baseProps(), searchMatchCount: 10 });
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
    expect(useSearchStore.getState().tabs.p1.currentMatchIndex).toBe(-1);
  });

  it('搜索提交不改写搜索历史存储（历史格式由 useSearchHistory 独占）', () => {
    const stored = [
      {
        query: 'KEEP',
        timestamp: 1700000000000,
        config: { regex: true, caseSensitive: false, wholeWord: false },
      },
    ];
    localStorage.setItem('loglayer_search_history', JSON.stringify(stored));

    const { result } = renderHook((p) => useSearch(p), { initialProps: baseProps() });
    act(() => {
      result.current.setSearchQuery('ERROR');
    });

    const saved = JSON.parse(localStorage.getItem('loglayer_search_history') ?? 'null');
    expect(saved).toEqual(stored);
  });
});

describe('useSearch 异步导航跨文件隔离', () => {
  const deferred = <T>() => {
    let resolve!: (value: T) => void;
    const promise = new Promise<T>((res) => {
      resolve = res;
    });
    return { promise, resolve };
  };

  beforeEach(() => {
    useSearchStore.setState({ tabs: {}, activePanelId: null });
    useSearchStore.getState().ensureTab('p1');
    useSearchStore.getState().ensureTab('p2');
    useSearchStore.getState().setQuery('p1', 'ERROR');
    mockGetNearestSearchRank.mockReset();
    mockGetSearchMatchIndex.mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('findNextSearchMatch 等待期间切换文件/面板时丢弃迟到结果', async () => {
    const nearest = deferred<number>();
    mockGetNearestSearchRank.mockReturnValueOnce(nearest.promise);
    mockGetSearchMatchIndex.mockResolvedValue(7);
    const { result, rerender } = renderHook((p) => useSearch(p), {
      initialProps: baseProps(),
    });

    let pending: Promise<number> = Promise.resolve(-1);
    act(() => {
      pending = result.current.findNextSearchMatch('next', 5);
    });
    rerender({ ...baseProps(), activeFileId: 'f2', activePanelId: 'p2' });

    let returned = 0;
    await act(async () => {
      nearest.resolve(3);
      returned = await pending;
    });
    expect(returned).toBe(-1);
    expect(mockGetSearchMatchIndex).not.toHaveBeenCalled();
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
  });

  it('jumpToRank 等待期间切换文件时丢弃迟到结果且不更新面板 rank', async () => {
    const matchIdx = deferred<number>();
    mockGetSearchMatchIndex.mockReturnValueOnce(matchIdx.promise);
    const { result, rerender } = renderHook((p) => useSearch(p), {
      initialProps: baseProps(),
    });

    let pending: Promise<number> = Promise.resolve(-1);
    act(() => {
      pending = result.current.jumpToRank(2);
    });
    rerender({ ...baseProps(), activeFileId: 'f2', activePanelId: 'p2' });

    let returned = 0;
    await act(async () => {
      matchIdx.resolve(10);
      returned = await pending;
    });
    expect(returned).toBe(-1);
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
  });

  it('jumpToRank 成功返回可视索引并记录当前匹配', async () => {
    mockGetSearchMatchIndex.mockResolvedValueOnce(7);
    const { result } = renderHook((p) => useSearch(p), { initialProps: baseProps() });
    let returned = -1;
    await act(async () => {
      returned = await result.current.jumpToRank(3);
    });
    expect(returned).toBe(7);
    expect(mockGetSearchMatchIndex).toHaveBeenCalledWith('f1', 3);
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(3);
    expect(useSearchStore.getState().tabs.p1.currentMatchIndex).toBe(7);
  });
});

describe('useSearch 连续导航乱序与查询变更隔离', () => {
  const deferred = <T>() => {
    let resolve!: (value: T) => void;
    const promise = new Promise<T>((res) => {
      resolve = res;
    });
    return { promise, resolve };
  };

  beforeEach(() => {
    useSearchStore.setState({ tabs: {}, activePanelId: null });
    useSearchStore.getState().ensureTab('p1');
    useSearchStore.getState().setQuery('p1', 'ERROR');
    mockGetNearestSearchRank.mockReset();
    mockGetSearchMatchIndex.mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('连续搜索导航乱序返回时仅应用最新请求结果', async () => {
    const first = deferred<number>();
    const second = deferred<number>();
    mockGetNearestSearchRank.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    mockGetSearchMatchIndex.mockImplementation((_fileId: string, rank: number) =>
      Promise.resolve(rank * 10),
    );
    const { result } = renderHook((p) => useSearch(p), { initialProps: baseProps() });

    let firstPromise: Promise<number> = Promise.resolve(-1);
    let secondPromise: Promise<number> = Promise.resolve(-1);
    act(() => {
      firstPromise = result.current.findNextSearchMatch('next', 5);
      secondPromise = result.current.findNextSearchMatch('next', 5);
    });

    let secondResult = 0;
    await act(async () => {
      second.resolve(2);
      secondResult = await secondPromise;
    });
    expect(secondResult).toBe(20);
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(2);

    let firstResult = 0;
    await act(async () => {
      first.resolve(5);
      firstResult = await firstPromise;
    });
    expect(firstResult).toBe(-1);
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(2);
    expect(useSearchStore.getState().tabs.p1.currentMatchIndex).toBe(20);
  });

  it('切回已有面板保留当前匹配 rank 且不误入搜索中状态', () => {
    vi.useFakeTimers();
    try {
      useSearchStore.setState({ tabs: {}, activePanelId: null });
      useSearchStore.getState().ensureTab('p1');
      useSearchStore.getState().ensureTab('p2');
      useSearchStore.getState().setQuery('p1', 'alpha');
      useSearchStore.getState().setQuery('p2', 'beta');
      mockSyncAll.mockClear();

      const panelProps = (activePanelId: string, activeFileId: string) => ({
        ...baseProps(),
        activePanelId,
        activeFileId,
      });
      const { rerender } = renderHook((p) => useSearch(p), {
        initialProps: panelProps('p2', 'f2'),
      });
      act(() => {
        vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS + LAYER_SYNC_DEBOUNCE_MS);
      });
      act(() => {
        useSearchStore.getState().setCurrentMatch('p2', 1, 20);
        useSearchStore.getState().setIsSearching('p2', false);
      });

      rerender(panelProps('p1', 'f1'));
      act(() => {
        vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS + LAYER_SYNC_DEBOUNCE_MS);
      });
      mockSyncAll.mockClear();

      rerender(panelProps('p2', 'f2'));
      const p2 = useSearchStore.getState().tabs.p2;
      expect(p2.currentMatchRank).toBe(1);
      expect(p2.currentMatchIndex).toBe(20);
      expect(p2.isSearching).toBe(false);

      act(() => {
        vi.advanceTimersByTime(SEARCH_DEBOUNCE_MS + LAYER_SYNC_DEBOUNCE_MS);
      });
      expect(mockSyncAll).toHaveBeenCalledWith(
        'f2',
        [],
        expect.objectContaining({ query: 'beta' }),
        expect.any(AbortSignal),
      );
      expect(useSearchStore.getState().tabs.p2.currentMatchRank).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it('等待期间输入新查询词后丢弃旧查询导航结果', async () => {
    const nearest = deferred<number>();
    mockGetNearestSearchRank.mockReturnValueOnce(nearest.promise);
    mockGetSearchMatchIndex.mockResolvedValue(70);
    const { result } = renderHook((p) => useSearch(p), { initialProps: baseProps() });

    let pending: Promise<number> = Promise.resolve(-1);
    act(() => {
      pending = result.current.findNextSearchMatch('next', 5);
    });
    act(() => {
      useSearchStore.getState().setQuery('p1', 'WARN');
    });

    let returned = 0;
    await act(async () => {
      nearest.resolve(3);
      returned = await pending;
    });
    expect(returned).toBe(-1);
    expect(mockGetSearchMatchIndex).not.toHaveBeenCalled();
    expect(useSearchStore.getState().tabs.p1.currentMatchRank).toBe(-1);
  });
});
