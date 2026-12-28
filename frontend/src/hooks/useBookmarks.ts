import { logger } from '../utils/logger';
import { useState, useEffect, useCallback, useMemo } from 'react';
import {
  getBookmarks,
  getBookmarkEntries,
  toggleBookmark as apiToggleBookmark,
  updateBookmarkComment as apiUpdateComment,
  clearBookmarks as apiClearBookmarks,
  getLinesByIndices,
  revealPhysicalLine,
} from '../bridge_client';
import { beginRequest, isRequestCurrent, useRequestScope } from '../store/requestScope';
import type { ContentAnchor, DisplayLayout } from '../generated/rpc';

export interface BookmarkPreview {
  index: number;
  text: string;
}

// 模块级 per-file 缓存（跨 hook 实例共享，仿 processedCache 模式）：
// 切换回已加载过的文件时立即渲染缓存值，后台静默刷新，避免"清空→加载中→显示"闪烁
const cache = new Map<
  string,
  {
    bookmarks: Record<number, string>;
    previews: Record<number, string>;
    anchors: Record<number, ContentAnchor>;
  }
>();

/** 删除某文件的书签缓存（重新索引/文件变更时调用） */
export function invalidateBookmarkCache(fileId: string): void {
  cache.delete(fileId);
}

export const useBookmarks = (activeFileId: string | null, fileGeneration = 0) => {
  const [bookmarks, setBookmarks] = useState<Record<number, string>>({});
  const [previews, setPreviews] = useState<Record<number, string>>({});
  const [bookmarkAnchors, setBookmarkAnchors] = useState<Record<number, ContentAnchor>>({});
  const [isLoading, setIsLoading] = useState(false);

  // Internal trigger for refreshes
  const [refreshTrigger, setRefreshTrigger] = useState(0);

  // 请求新鲜度：文件/代次切换或卸载时让旧请求立即过期；同文件刷新按最新请求生效。
  useRequestScope('bookmarks', `${activeFileId ?? ''}|${fileGeneration}`);
  useRequestScope('bookmarks-jump', activeFileId ?? '');

  const fetchBookmarks = useCallback(async () => {
    const token = beginRequest('bookmarks');
    const isCurrent = () => isRequestCurrent(token);

    if (!activeFileId) {
      setBookmarks({});
      setPreviews({});
      setBookmarkAnchors({});
      setIsLoading(false);
      return;
    }

    // 命中缓存：先同步渲染缓存值（立即显示），再后台 fetch 刷新；
    // 未命中缓存时必须清空旧文件状态，避免跨文件书签标记/预览短暂泄漏
    const cached = cache.get(activeFileId);
    if (cached) {
      setBookmarks(cached.bookmarks);
      setPreviews(cached.previews);
      setBookmarkAnchors(cached.anchors);
    } else {
      setBookmarks({});
      setPreviews({});
      setBookmarkAnchors({});
    }

    try {
      setIsLoading(true);
      const entries =
        typeof getBookmarkEntries === 'function' ? await getBookmarkEntries(activeFileId) : null;
      if (!isCurrent()) return;
      let b: Record<number, string> = {};
      const anchors: Record<number, ContentAnchor> = {};
      if (entries) {
        for (const entry of entries) {
          b[entry.lineIndex] = entry.comment;
          if (entry.anchor) anchors[entry.lineIndex] = entry.anchor;
        }
      } else {
        b = await getBookmarks(activeFileId);
        if (!isCurrent()) return;
      }

      setBookmarks(b);
      setBookmarkAnchors(anchors);
      cache.set(activeFileId, { bookmarks: b, previews: {}, anchors });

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
      cache.set(activeFileId, { bookmarks: b, previews: newPreviews, anchors });
    } catch (e) {
      logger.error('useBookmarks', 'Fetch error:', e);
    } finally {
      if (isCurrent()) setIsLoading(false);
    }
  }, [activeFileId, fileGeneration]);

  useEffect(() => {
    fetchBookmarks();
  }, [fetchBookmarks, refreshTrigger]);

  // 写回缓存（乐观更新后同步，保证切换文件时立即显示最新值）
  const writeCache = useCallback(
    (
      fileId: string,
      next: Record<number, string>,
      nextPreviews?: Record<number, string>,
      nextAnchors?: Record<number, ContentAnchor>,
    ) => {
      const prev = cache.get(fileId) || { bookmarks: {}, previews: {}, anchors: {} };
      cache.set(fileId, {
        bookmarks: next,
        previews: nextPreviews !== undefined ? nextPreviews : prev.previews,
        anchors: nextAnchors !== undefined ? nextAnchors : prev.anchors,
      });
    },
    [],
  );

  // 共享输入防线：所有书签写入/跳转只接受非负安全整数行号（0-based 物理行），
  // 防止右键菜单/骨架行/脏调用以 undefined、NaN、负数或小数写入乐观缓存或 RPC。
  const isValidLineIndex = useCallback(
    (lineIndex: number) => Number.isSafeInteger(lineIndex) && lineIndex >= 0,
    [],
  );

  const toggle = useCallback(
    async (lineIndex: number) => {
      if (!activeFileId || !isValidLineIndex(lineIndex)) return;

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
    [activeFileId, writeCache, isValidLineIndex],
  );

  const updateComment = useCallback(
    async (lineIndex: number, comment: string) => {
      if (!activeFileId || !isValidLineIndex(lineIndex)) return;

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
    [activeFileId, writeCache, isValidLineIndex],
  );

  const clear = useCallback(async () => {
    if (!activeFileId) return;

    if (!window.confirm('确定要清除所有书签吗？')) return;

    setBookmarks({});
    setPreviews({});
    setBookmarkAnchors({});
    writeCache(activeFileId, {}, {}, {});
    try {
      await apiClearBookmarks(activeFileId);
      setRefreshTrigger((t) => t + 1);
    } catch (e) {
      logger.error('useBookmarks', 'Clear error:', e);
      setRefreshTrigger((t) => t + 1);
    }
  }, [activeFileId, writeCache]);

  const jumpTo = useCallback(
    async (
      lineIndex: number,
      onJump: (displayIndex: number, layout: DisplayLayout, physicalIndex: number) => void,
    ) => {
      if (!activeFileId || !isValidLineIndex(lineIndex)) return;
      const token = beginRequest('bookmarks-jump');
      const revealed = await revealPhysicalLine(activeFileId, lineIndex);
      // 等待期间已切换文件/卸载：丢弃旧文件跳转结果，避免滚动到新文件错误行
      if (!isRequestCurrent(token) || !revealed || revealed.displayIndex < 0) return;
      onJump(revealed.displayIndex, revealed.layout, lineIndex);
    },
    [activeFileId, isValidLineIndex],
  );

  const danglingBookmarks = useMemo(() => {
    const out: Record<number, boolean> = {};
    for (const [key, anchor] of Object.entries(bookmarkAnchors)) {
      if (anchor?.dangling) out[Number(key)] = true;
    }
    return out;
  }, [bookmarkAnchors]);

  return {
    bookmarks,
    previews,
    bookmarkAnchors,
    danglingBookmarks,
    isLoading,
    toggle,
    updateComment,
    clear,
    jumpTo,
    refresh: () => setRefreshTrigger((t) => t + 1),
  };
};
