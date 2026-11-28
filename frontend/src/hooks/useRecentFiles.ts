import { useCallback, useState } from 'react';

export interface RecentFile {
  path: string;
  name: string;
  lastOpened: number;
}

const STORAGE_KEY = 'loglayer_recent_files';
const MAX_RECENT_FILES = 12;

function loadRecentFiles(): RecentFile[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is RecentFile =>
          item && typeof item.path === 'string' && typeof item.name === 'string',
      )
      .slice(0, MAX_RECENT_FILES);
  } catch {
    return [];
  }
}

function persist(files: RecentFile[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(files));
  } catch (error) {
    console.error('[RecentFiles] Failed to persist:', error);
  }
}

export function useRecentFiles() {
  const [recentFiles, setRecentFiles] = useState<RecentFile[]>(loadRecentFiles);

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
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      /* ignore */
    }
  }, []);

  return { recentFiles, addRecentFile, removeRecentFile, clearRecentFiles };
}
