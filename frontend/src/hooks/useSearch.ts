/**
 * useSearch - Search state and operations hook
 *
 * Manages search query, config, match navigation, and sync with backend.
 * Includes local state management and F3 keyboard shortcuts.
 */

import React, { useCallback, useMemo, useEffect, useRef } from 'react';
import { syncAll, getSearchMatchIndex, getNearestSearchRank } from '../bridge_client';
import { LogLayer } from '../types';
import type { SearchConfig, SearchMode } from '../types';
import { useSearchStore } from '../store/searchStore';
import { timingLog } from '../utils/timing';
import { useDebouncedValue, SEARCH_DEBOUNCE_MS } from './useDebouncedValue';

/** 数据层配置变更触发后端 syncAll 的防抖窗口（layer-interaction-redesign D6） */
export const LAYER_SYNC_DEBOUNCE_MS = 400;

export type { SearchConfig, SearchMode };

export interface UseSearchProps {
  activeFileId: string | null;
  /** 当前激活面板 id（dockview panelId）；切 tab 时按此读写 per-tab 搜索状态 */
  activePanelId: string | null;
  layers: LogLayer[];
  layersFunctionalHash: string;
  lineCount: number;
  searchMatchCount: number;
  setProcessedCache: React.Dispatch<React.SetStateAction<Record<string, any>>>;
}

export interface UseSearchReturn {
  // State
  searchQuery: string;
  setSearchQuery: (query: string) => void;
  searchConfig: SearchConfig;
  setSearchConfig: React.Dispatch<React.SetStateAction<SearchConfig>>;

  // Match state
  currentMatchRank: number;
  setCurrentMatchRank: (rank: number) => void;
  currentMatchIndex: number;
  isSearching: boolean;
  setIsSearching: (searching: boolean) => void;

  // Computed
  searchMatchCount: number;
  currentMatchNumber: number;

  // Operations
  findNextSearchMatch: (direction: 'next' | 'prev', fromIndex?: number | null) => Promise<number>;
  /** 跳到指定 rank 的匹配（返回物理行号，-1 失败） */
  jumpToRank: (rank: number) => Promise<number>;
  clearSearch: () => void;
}

export function useSearch({
  activeFileId,
  activePanelId,
  layers,
  layersFunctionalHash,
  lineCount,
  searchMatchCount,
  setProcessedCache,
}: UseSearchProps): UseSearchReturn {
  // === per-tab 搜索状态（zustand store，按 activePanelId 路由）===
  // 切 tab 时 activePanelId 变化 → 各状态自动读回该面板上次的词/配置/rank
  const tab = useSearchStore((s) => (activePanelId ? s.tabs[activePanelId] : null));
  const ensureTab = useSearchStore((s) => s.ensureTab);
  const setQuery = useSearchStore((s) => s.setQuery);
  const setConfig = useSearchStore((s) => s.setConfig);
  const setCurrentMatch = useSearchStore((s) => s.setCurrentMatch);
  const setIsSearchingStore = useSearchStore((s) => s.setIsSearching);
  // 最新文件/面板引用：异步导航响应返回后校验是否已切换，丢弃过期结果
  const activeFileIdRef = useRef(activeFileId);
  activeFileIdRef.current = activeFileId;
  const activePanelIdRef = useRef(activePanelId);
  activePanelIdRef.current = activePanelId;
  const setFindVisible = useSearchStore((s) => s.setFindVisible);
  const clearSearchStore = useSearchStore((s) => s.clearSearch);
  const bumpSearchSeq = useSearchStore((s) => s.bumpSearchSeq);

  useEffect(() => {
    if (activePanelId) ensureTab(activePanelId);
  }, [activePanelId, ensureTab]);

  const searchQuery = tab?.query ?? '';
  const searchConfig = useMemo<SearchConfig>(
    () =>
      tab?.config ?? {
        regex: false,
        caseSensitive: false,
        wholeWord: false,
        mode: 'highlight' as SearchMode,
      },
    [tab?.config],
  );
  const searchConfigKey = `${!!searchConfig.regex}${!!searchConfig.caseSensitive}${!!searchConfig.wholeWord}${searchConfig.mode ?? 'highlight'}`;
  // 最新搜索上下文引用与导航请求序号：查询/配置变化或新导航请求后丢弃迟到响应
  const searchQueryRef = useRef(searchQuery);
  searchQueryRef.current = searchQuery;
  const searchConfigKeyRef = useRef(searchConfigKey);
  searchConfigKeyRef.current = searchConfigKey;
  const searchNavSeqRef = useRef(0);
  useEffect(
    () => () => {
      searchNavSeqRef.current += 1;
    },
    [],
  );
  const currentMatchRank = tab?.currentMatchRank ?? -1;
  const currentMatchIndex = tab?.currentMatchIndex ?? -1;
  const isSearching = tab?.isSearching ?? false;

  // Sync with backend when layers or search changes
  // 统一单层防抖（D5）：searchQuery 经 250ms 防抖后驱动同步，所有搜索入口延迟一致。
  // 以 per-tab 面板 id 作为防抖 resetKey：切 tab 立即采用新面板查询，不携带旧面板防抖值。
  // 仅当该面板自身 query 相对其上次值变化（新搜索）才重置 rank；
  // 切 tab（activePanelId 变化）不重置，保留各面板导航位置。
  const debouncedQuery = useDebouncedValue(searchQuery, SEARCH_DEBOUNCE_MS, activePanelId);
  const lastQueryByPanelRef = useRef<Record<string, string>>({});
  useEffect(() => {
    if (!activeFileId) return;

    const isNewSearch =
      !activePanelId || debouncedQuery !== lastQueryByPanelRef.current[activePanelId];
    if (activePanelId) lastQueryByPanelRef.current[activePanelId] = debouncedQuery;

    const searchConf = debouncedQuery
      ? {
          query: debouncedQuery,
          regex: searchConfig.regex,
          caseSensitive: searchConfig.caseSensitive,
          wholeWord: searchConfig.wholeWord ?? false,
          mode: searchConfig.mode ?? 'highlight',
        }
      : null;

    if (debouncedQuery && isNewSearch) {
      if (activePanelId) {
        setIsSearchingStore(activePanelId, true);
        setCurrentMatch(activePanelId, -1, -1);
      }

      // Clear current matches to indicate loading
      setProcessedCache((prev) => ({
        ...prev,
        [activeFileId]: { ...prev[activeFileId], searchMatchCount: 0 },
      }));
    }

    // 搜索触发递增请求序号（D6）：供 App 端 pipelineFinished 过期判定
    if (searchConf && activePanelId) {
      bumpSearchSeq(activePanelId);
    }

    // 数据层配置防抖（layer-interaction-redesign D6）：layersFunctionalHash 变化
    // （含 FILTER/TRANSFORM 配置输入）经 400ms 防抖后才触发后端 syncAll 重算；
    // 视觉层渲染在前端本地（直接读 layer config）不受此影响，保持实时。
    // 在途请求可取消（D6）：新触发/依赖变化/卸载时先执行上一轮 cleanup → abort 挂起请求；
    // AbortError 由 syncAll 静默吞掉，不抛未捕获异常。
    const controller = new AbortController();
    const syncTimer = setTimeout(() => {
      syncAll(activeFileId, layers, searchConf, controller.signal);
      timingLog('sync_all.request', activeFileId, searchConf ? 'search' : 'no-search');

      if (!debouncedQuery && activePanelId) {
        setIsSearchingStore(activePanelId, false);
        setCurrentMatch(activePanelId, -1, -1);
      }
    }, LAYER_SYNC_DEBOUNCE_MS);

    return () => {
      clearTimeout(syncTimer);
      controller.abort();
    };
  }, [
    layersFunctionalHash,
    debouncedQuery,
    searchConfig,
    activeFileId,
    activePanelId,
    lineCount,
    setProcessedCache,
    setIsSearchingStore,
    setCurrentMatch,
  ]);

  // Current match number (1-indexed position)
  const currentMatchNumber = useMemo(() => {
    if (currentMatchRank === -1 || !searchQuery) return 0;
    return currentMatchRank + 1;
  }, [currentMatchRank, searchQuery]);

  // Find next/prev match
  const findNextSearchMatch = useCallback(
    async (direction: 'next' | 'prev', fromIndex?: number | null): Promise<number> => {
      // [MODIFIED] Robust check - searchQuery, activeFileId, activePanelId are mandatory.
      // searchMatchCount might be 0 in current render but we still want to try backend jump if fromIndex is provided.
      if (!searchQuery || !activeFileId || !activePanelId) return -1;
      const requestFileId = activeFileId;
      const requestPanelId = activePanelId;
      const requestQuery = searchQuery;
      const requestConfigKey = searchConfigKey;
      const seq = ++searchNavSeqRef.current;
      const isStale = () =>
        activeFileIdRef.current !== requestFileId ||
        activePanelIdRef.current !== requestPanelId ||
        searchQueryRef.current !== requestQuery ||
        searchConfigKeyRef.current !== requestConfigKey ||
        searchNavSeqRef.current !== seq;

      let nextRank: number;

      // Logic: If fromIndex is provided (e.g., current highlighted/cursor line),
      // we find the nearest match from there. Otherwise we use currentMatchRank.
      const effectiveCurrentIndex = fromIndex !== undefined && fromIndex !== null ? fromIndex : -1;

      if (effectiveCurrentIndex !== -1) {
        // Use backend to find nearest match rank from current line
        nextRank = await getNearestSearchRank(requestFileId, effectiveCurrentIndex, direction);
        if (isStale()) return -1;
      } else {
        // Sequential navigation. Even if searchMatchCount is stale/0, a
        // new search should still ask the backend for rank 0 (first match)
        // instead of giving up — pipelineFinished may fire before React
        // commits the new match count.
        if (currentMatchRank === -1) {
          // If no current match, jump to first/last based on direction
          nextRank = direction === 'next' ? 0 : Math.max(0, searchMatchCount - 1);
        } else if (searchMatchCount <= 0) {
          nextRank = 0;
        } else {
          if (direction === 'next') {
            nextRank = (currentMatchRank + 1) % searchMatchCount;
          } else {
            nextRank = (currentMatchRank - 1 + searchMatchCount) % searchMatchCount;
          }
        }
      }

      // Final safety check for rank validity
      if (nextRank !== -1) {
        const index = await getSearchMatchIndex(requestFileId, nextRank);
        if (isStale()) return -1;
        setCurrentMatch(requestPanelId, nextRank, index);
        return index;
      }

      return -1;
    },
    [
      searchQuery,
      searchConfigKey,
      searchMatchCount,
      currentMatchRank,
      activeFileId,
      activePanelId,
      setCurrentMatch,
    ],
  );

  // 提交搜索词：per-tab 状态由 searchStore 管理，搜索历史由 useSearchHistory 独占
  const setSearchQuery = useCallback(
    (query: string) => {
      if (!activePanelId) return;
      setQuery(activePanelId, query);
    },
    [activePanelId, setQuery],
  );

  // Jump to specific rank (returns physical line index, -1 on failure)
  const jumpToRank = useCallback(
    async (rank: number): Promise<number> => {
      if (!searchQuery || !activeFileId || !activePanelId || rank < 0) return -1;
      const requestFileId = activeFileId;
      const requestPanelId = activePanelId;
      const requestQuery = searchQuery;
      const requestConfigKey = searchConfigKey;
      const seq = ++searchNavSeqRef.current;
      const index = await getSearchMatchIndex(requestFileId, rank);
      if (index === -1) return -1;
      // 等待期间切换文件/面板、查询/配置变化或有更新导航请求：丢弃过期跳转
      if (
        activeFileIdRef.current !== requestFileId ||
        activePanelIdRef.current !== requestPanelId ||
        searchQueryRef.current !== requestQuery ||
        searchConfigKeyRef.current !== requestConfigKey ||
        searchNavSeqRef.current !== seq
      ) {
        return -1;
      }
      setCurrentMatch(requestPanelId, rank, index);
      return index;
    },
    [searchQuery, searchConfigKey, activeFileId, activePanelId, setCurrentMatch],
  );

  // Clear search
  const clearSearch = useCallback(() => {
    if (!activePanelId) return;
    clearSearchStore(activePanelId);
  }, [activePanelId, clearSearchStore]);

  // F3/Shift+F3 keyboard shortcuts for search result navigation
  useEffect(() => {
    const handleF3 = async (e: KeyboardEvent) => {
      if (e.key !== 'F3') return;
      e.preventDefault();

      const direction = e.shiftKey ? 'prev' : 'next';
      await findNextSearchMatch(direction);
    };

    window.addEventListener('keydown', handleF3);
    return () => window.removeEventListener('keydown', handleF3);
  }, [findNextSearchMatch]);

  return {
    searchQuery,
    setSearchQuery,
    searchConfig,
    setSearchConfig: (patch: React.SetStateAction<SearchConfig>) => {
      if (!activePanelId) return;
      const next = typeof patch === 'function' ? patch(searchConfig) : patch;
      setConfig(activePanelId, next);
    },
    currentMatchRank,
    setCurrentMatchRank: (rank: number) => {
      if (!activePanelId) return;
      setCurrentMatch(activePanelId, rank, currentMatchIndex);
    },
    currentMatchIndex,
    isSearching,
    setIsSearching: (searching: boolean) => {
      if (!activePanelId) return;
      setIsSearchingStore(activePanelId, searching);
    },
    searchMatchCount,
    currentMatchNumber,
    findNextSearchMatch,
    jumpToRank,
    clearSearch,
  };
}
