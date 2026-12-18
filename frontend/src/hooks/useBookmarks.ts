import { logger } from '../utils/logger';
import { useState, useEffect, useCallback, useRef } from 'react';
import {
  getBookmarks,
  toggleBookmark as apiToggleBookmark,
  updateBookmarkComment as apiUpdateComment,
  clearBookmarks as apiClearBookmarks,
  getLinesByIndices,
  physicalToVisualIndex,
} from '../bridge_client';

export interface BookmarkPreview {
  index: number;
  text: string;
}

// 模块级 per-file 缓存（跨 hook 实例共享，仿 processedCache 模式）：
// 切换回已加载过的文件时立即渲染缓存值，后台静默刷新，避免"清空→加载中→显示"闪烁
const cache = new Map<
  string,
  { bookmarks: Record<number, string>; previews: Record<number, string> }
>();

/** 删除某文件的书签缓存（重新索引/文件变更时调用） */
export function invalidateBookmarkCache(fileId: string): void {
  cache.delete(fileId);
}

export const useBookmarks = (activeFileId: string | null, fileGeneration = 0) => {
  const [bookmarks, setBookmarks] = useState<Record<number, string>>({});
  const [previews, setPreviews] = useState<Record<number, string>>({});
  const [isLoading, setIsLoading] = useState(false);

  // Internal trigger for refreshes
  const [refreshTrigger, setRefreshTrigger] = useState(0);

  // 记录当前请求对应的 fileId，防止旧文件的异步响应覆盖新文件状态
  const fileIdRef = useRef<string | null>(activeFileId);
  const generationRef = useRef(fileGeneration);
  fileIdRef.current = activeFileId;
  generationRef.current = fileGeneration;
  // 同一文件可能因 refreshTrigger 连续发起多次请求，用单调序号丢弃迟到响应。
  const requestSeqRef = useRef(0);

  const fetchBookmarks = useCallback(async () => {
    const seq = ++requestSeqRef.current;
    const isCurrent = () =>
      requestSeqRef.current === seq &&
      fileIdRef.current === activeFileId &&
      generationRef.current === fileGeneration;

    if (!activeFileId) {
      setBookmarks({});
      setPreviews({});
      setIsLoading(false);
      return;
    }

    // 命中缓存：先同步渲染缓存值（立即显示），再后台 fetch 刷新；
    // 未命中缓存时必须清空旧文件状态，避免跨文件书签标记/预览短暂泄漏
    const cached = cache.get(activeFileId);
    if (cached) {
      setBookmarks(cached.bookmarks);
      setPreviews(cached.previews);
    } else {
      setBookmarks({});
      setPreviews({});
    }

    try {
      setIsLoading(true);
      const b = await getBookmarks(activeFileId);
      if (!isCurrent()) return;

      setBookmarks(b);
      cache.set(activeFileId, { bookmarks: b, previews: {} });

      // Fetch previews for the bookmarks (limited to first 50)
      const indices = Object.keys(b).map(Number);
      const newPreviews: Record<number, string> = {};
      if (indices.length > 0) {
        const lines = await getLinesByIndices(activeFileId, indices.slice(0, 50));
        logger.debug('useBookmarks', 'Preview fetch:', {
          indices,
          linesReturned: lines?.length,
          lines,
        });
        if (Array.isArray(lines)) {
          lines.forEach((l) => {
            if (l && typeof l.index === 'number' && typeof l.text === 'string') {
              newPreviews[l.index] = l.text.length > 60 ? l.text.slice(0, 60) + '...' : l.text;
            }
          });
        }
      }
      if (!isCurrent()) return;
      setPreviews(newPreviews);
      cache.set(activeFileId, { bookmarks: b, previews: newPreviews });
    } catch (e) {
      logger.error('useBookmarks', 'Fetch error:', e);
    } finally {
      if (isCurrent()) setIsLoading(false);
    }
  }, [activeFileId, fileGeneration]);

  useEffect(() => {
    fileIdRef.current = activeFileId;
    fetchBookmarks();
  }, [fetchBookmarks, refreshTrigger]);

  // 写回缓存（乐观更新后同步，保证切换文件时立即显示最新值）
  const writeCache = useCallback(
    (fileId: string, next: Record<number, string>, nextPreviews?: Record<number, string>) => {
      const prev = cache.get(fileId) || { bookmarks: {}, previews: {} };
      cache.set(fileId, {
        bookmarks: next,
        previews: nextPreviews !== undefined ? nextPreviews : prev.previews,
      });
    },
    [],
  );

  const toggle = useCallback(
    async (lineIndex: number) => {
      if (!activeFileId) return;

      // Optimistic update
      setBookmarks((prev) => {
        const next = { ...prev };
        if (lineIndex in next) {
          delete next[lineIndex];
        } else {
          next[lineIndex] = '';
        }
        writeCache(activeFileId, next);
        return next;
      });

      try {
        await apiToggleBookmark(activeFileId, lineIndex);
        // Refresh both bookmarks AND previews
        setRefreshTrigger((t) => t + 1);
      } catch (e) {
        logger.error('useBookmarks', 'Toggle error:', e);
        setRefreshTrigger((t) => t + 1); // Rollback/Refresh
      }
    },
    [activeFileId, writeCache],
  );

  const updateComment = useCallback(
    async (lineIndex: number, comment: string) => {
      if (!activeFileId) return;

      // Optimistic update
      setBookmarks((prev) => {
        const next = {
          ...prev,
          [lineIndex]: comment,
        };
        writeCache(activeFileId, next);
        return next;
      });

      try {
        await apiUpdateComment(activeFileId, lineIndex, comment);
        // Refresh both bookmarks AND previews
        setRefreshTrigger((t) => t + 1);
      } catch (e) {
        logger.error('useBookmarks', 'Comment update error:', e);
        setRefreshTrigger((t) => t + 1);
      }
    },
    [activeFileId, writeCache],
  );

  const clear = useCallback(async () => {
    if (!activeFileId) return;

    if (!window.confirm('确定要清除所有书签吗？')) return;

    setBookmarks({});
    setPreviews({});
    writeCache(activeFileId, {}, {});
    try {
      await apiClearBookmarks(activeFileId);
      setRefreshTrigger((t) => t + 1);
    } catch (e) {
      logger.error('useBookmarks', 'Clear error:', e);
      setRefreshTrigger((t) => t + 1);
    }
  }, [activeFileId, writeCache]);

  const jumpTo = useCallback(
    async (lineIndex: number, onJump: (visualIdx: number) => void) => {
      if (!activeFileId) return;
      const requestedFileId = activeFileId;
      const visualIdx = await physicalToVisualIndex(requestedFileId, lineIndex);
      // 等待期间已切换文件：丢弃旧文件跳转结果，避免滚动到新文件错误行
      if (fileIdRef.current !== requestedFileId) return;
      onJump(visualIdx);
    },
    [activeFileId],
  );

  return {
    bookmarks,
    previews,
    isLoading,
    toggle,
    updateComment,
    clear,
    jumpTo,
    refresh: () => setRefreshTrigger((t) => t + 1),
  };
};
