import { create } from 'zustand';
import type { SearchConfig } from '../types';
import type { WorkspaceSearchResult } from '../bridge_client';

/**
 * 工作区搜索会话状态（fix-search-ux-and-rg-integration）。
 *
 * 与组件生命周期解耦：切换侧栏视图或打开帮助不再清空查询/结果。
 * 状态按工作区根目录隔离，切换根目录时重置。
 */

const DEFAULT_CONFIG: SearchConfig = {
  regex: false,
  caseSensitive: false,
  wholeWord: false,
  mode: 'highlight',
};

interface WorkspaceSearchState {
  rootPath: string | null;
  query: string;
  config: SearchConfig;
  result: WorkspaceSearchResult | null;
  lastQuery: string;
  lastConfig: SearchConfig;
  error: string | null;
  ensureRoot: (rootPath: string | null) => void;
  reset: () => void;
  setQuery: (query: string) => void;
  setConfig: (patch: Partial<SearchConfig>) => void;
  beginSearch: (rootPath: string, query: string, config: SearchConfig) => void;
  applyResult: (rootPath: string, result: WorkspaceSearchResult) => void;
  applyError: (rootPath: string, error: string) => void;
}

export const useWorkspaceSearchStore = create<WorkspaceSearchState>()((set, get) => ({
  rootPath: null,
  query: '',
  config: { ...DEFAULT_CONFIG },
  result: null,
  lastQuery: '',
  lastConfig: { ...DEFAULT_CONFIG },
  error: null,

  ensureRoot: (rootPath) => {
    if (get().rootPath === rootPath) return;
    set({
      rootPath,
      query: '',
      config: { ...DEFAULT_CONFIG },
      result: null,
      lastQuery: '',
      lastConfig: { ...DEFAULT_CONFIG },
      error: null,
    });
  },

  reset: () =>
    set({
      rootPath: null,
      query: '',
      config: { ...DEFAULT_CONFIG },
      result: null,
      lastQuery: '',
      lastConfig: { ...DEFAULT_CONFIG },
      error: null,
    }),

  setQuery: (query) => set({ query }),

  setConfig: (patch) => set((state) => ({ config: { ...state.config, ...patch } })),

  beginSearch: (rootPath, query, config) => {
    if (get().rootPath !== rootPath) return;
    set({ lastQuery: query, lastConfig: { ...config }, result: null, error: null });
  },

  applyResult: (rootPath, result) => {
    if (get().rootPath !== rootPath) return;
    set({ result, error: null });
  },

  applyError: (rootPath, error) => {
    if (get().rootPath !== rootPath) return;
    set({ result: null, error });
  },
}));
