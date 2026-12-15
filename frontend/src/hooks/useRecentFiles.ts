import { useCallback, useState } from 'react';
import { STORAGE_KEYS, readJson, writeJson, removeKey } from '../utils/storage';

export interface RecentFile {
  path: string;
  name: string;
  lastOpened: number;
}

const MAX_RECENT_FILES = 12;

function normalizeRecentFiles(raw: unknown): RecentFile[] {
  if (!Array.isArray(raw)) return [];
  const files: RecentFile[] = [];
  const seen = new Set<string>();
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const candidate = item as Partial<RecentFile>;
    const path = typeof candidate.path === 'string' ? candidate.path.trim() : '';
    const name = typeof candidate.name === 'string' ? candidate.name.trim() : '';
    if (!path || !name || seen.has(path)) continue;
    seen.add(path);
    const lastOpened =
      typeof candidate.lastOpened === 'number' &&
      Number.isFinite(candidate.lastOpened) &&
      candidate.lastOpened > 0
        ? candidate.lastOpened
        : 0;
    files.push({ path, name, lastOpened });
    if (files.length >= MAX_RECENT_FILES) break;
  }
  return files;
}

function persist(files: RecentFile[]) {
  writeJson(STORAGE_KEYS.recentFiles, files);
}

export function useRecentFiles() {
  const [recentFiles, setRecentFiles] = useState<RecentFile[]>(() =>
    readJson(STORAGE_KEYS.recentFiles, normalizeRecentFiles, []),
  );

  const addRecentFile = useCallback((path: string, name: string) => {
    if (!path) return;
    setRecentFiles((prev) => {
      const next = [
        { path, name, lastOpened: Date.now() },
        ...prev.filter((file) => file.path !== path),
      ].slice(0, MAX_RECENT_FILES);
      persist(next);
      return next;
    });
  }, []);

  const removeRecentFile = useCallback((path: string) => {
    setRecentFiles((prev) => {
      const next = prev.filter((file) => file.path !== path);
      persist(next);
      return next;
    });
  }, []);

  const clearRecentFiles = useCallback(() => {
    setRecentFiles([]);
    removeKey(STORAGE_KEYS.recentFiles);
  }, []);

  return { recentFiles, addRecentFile, removeRecentFile, clearRecentFiles };
}
