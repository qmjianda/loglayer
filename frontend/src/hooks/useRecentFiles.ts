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
  return raw
    .filter(
      (item): item is RecentFile =>
        !!item &&
        typeof item === 'object' &&
        typeof (item as RecentFile).path === 'string' &&
        typeof (item as RecentFile).name === 'string',
    )
    .slice(0, MAX_RECENT_FILES);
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
