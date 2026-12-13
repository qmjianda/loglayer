import { useState, useCallback, useEffect, useRef } from 'react';
import { STORAGE_KEYS, readJson, writeJson, removeKey } from '../utils/storage';

export interface SearchHistoryItem {
  query: string;
  timestamp: number;
  config: {
    regex: boolean;
    caseSensitive: boolean;
    wholeWord?: boolean;
  };
}

const DEFAULT_HISTORY_LIMIT = 50;
const MAX_HISTORY_LIMIT = 200;

function getHistoryLimit(): number {
  const parsed = readJson<Record<string, unknown> | null>(
    STORAGE_KEYS.settings,
    (raw) => (raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : null),
    null,
  );
  const raw = parsed?.searchHistoryLimit;
  const value =
    typeof raw === 'number'
      ? raw
      : typeof raw === 'string' && raw.trim() !== ''
        ? Number(raw)
        : Number.NaN;
  if (Number.isFinite(value) && value > 0) {
    return Math.min(MAX_HISTORY_LIMIT, Math.max(1, Math.floor(value)));
  }
  return DEFAULT_HISTORY_LIMIT;
}

function persistHistory(items: SearchHistoryItem[]): void {
  writeJson(STORAGE_KEYS.searchHistory, items);
}

function normalizeConfig(raw: unknown): SearchHistoryItem['config'] {
  const config = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {};
  return {
    regex: config.regex === true,
    caseSensitive: config.caseSensitive === true,
    wholeWord: config.wholeWord === true,
  };
}

/**
 * 单条历史规范化：兼容旧版字符串条目，补齐缺失/非法的 config。
 * 无法识别的条目返回 null，由调用方过滤。
 */
function normalizeHistoryItem(raw: unknown): SearchHistoryItem | null {
  if (typeof raw === 'string') {
    const query = raw.trim();
    return query ? { query, timestamp: Date.now(), config: normalizeConfig(undefined) } : null;
  }
  if (!raw || typeof raw !== 'object') return null;

  const item = raw as Record<string, unknown>;
  const query = typeof item.query === 'string' ? item.query.trim() : '';
  if (!query) return null;

  const timestamp =
    typeof item.timestamp === 'number' && Number.isFinite(item.timestamp) && item.timestamp > 0
      ? item.timestamp
      : Date.now();
  return { query, timestamp, config: normalizeConfig(item.config) };
}

/** localStorage 是外部输入：非数组/损坏条目一律丢弃，保证状态里只有合法对象。 */
function normalizeSearchHistory(raw: unknown): SearchHistoryItem[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const items: SearchHistoryItem[] = [];
  for (const entry of raw) {
    const item = normalizeHistoryItem(entry);
    if (!item || seen.has(item.query)) continue;
    seen.add(item.query);
    items.push(item);
  }
  return items;
}

export function useSearchHistory() {
  const [searchHistory, setSearchHistory] = useState<SearchHistoryItem[]>([]);
  const limitRef = useRef(getHistoryLimit());

  useEffect(() => {
    const items = readJson(STORAGE_KEYS.searchHistory, normalizeSearchHistory, []);
    setSearchHistory(items);
    // 迁移/修正后的结果写回，后续读取保持单一对象格式
    if (items.length > 0) {
      persistHistory(items);
    } else {
      removeKey(STORAGE_KEYS.searchHistory);
    }
  }, []);

  useEffect(() => {
    limitRef.current = getHistoryLimit();
  }, [searchHistory]);

  const addToHistory = useCallback((query: string, config: SearchHistoryItem['config']) => {
    if (!query.trim()) return;

    setSearchHistory((prev) => {
      const filtered = prev.filter((item) => item.query !== query);
      const newItem: SearchHistoryItem = {
        query,
        timestamp: Date.now(),
        config: normalizeConfig(config),
      };
      const limited = [newItem, ...filtered].slice(0, limitRef.current);
      persistHistory(limited);
      return limited;
    });
  }, []);

  const removeFromHistory = useCallback((index: number) => {
    setSearchHistory((prev) => {
      const filtered = prev.filter((_, i) => i !== index);
      persistHistory(filtered);
      return filtered;
    });
  }, []);

  const clearHistory = useCallback(() => {
    setSearchHistory([]);
    removeKey(STORAGE_KEYS.searchHistory);
  }, []);

  return {
    searchHistory,
    addToHistory,
    removeFromHistory,
    clearHistory,
  };
}
