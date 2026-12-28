import { logger } from '../utils/logger';
import { useEffect, useRef } from 'react';
import { getNearestBookmarkPhysical, revealPhysicalLine } from '../bridge_client';
import { isEditableEventTarget } from '../utils/keyboard';
import { beginRequest, isRequestCurrent, useRequestScope } from '../store/requestScope';
import type { DisplayLayout } from '../generated/rpc';

interface UseBookmarkLogicProps {
  activeFileId: string | null;
  /** 当前高亮物理行（0-based）；F2 导航以物理行顺序为基准 */
  highlightedPhysical: number | null;
  setHighlightedIndex: (index: number | null) => void;
  setHighlightedPhysical?: (index: number | null) => void;
  setScrollToIndex: (index: number | null) => void;
  /** 展开隐藏段后同步宿主显示布局 */
  onDisplayLayoutObserved?: (fileId: string, layout: DisplayLayout) => void;
}

export const useBookmarkLogic = ({
  activeFileId,
  highlightedPhysical,
  setHighlightedIndex,
  setHighlightedPhysical,
  setScrollToIndex,
  onDisplayLayoutObserved,
}: UseBookmarkLogicProps) => {
  const scrollTimeoutRef = useRef<number | null>(null);
  const layoutObservedRef = useRef(onDisplayLayoutObserved);
  layoutObservedRef.current = onDisplayLayoutObserved;
  // 导航请求新鲜度（切换文件/物理行/卸载或更新导航请求后丢弃迟到结果）。
  const navScope = 'bookmark-nav';
  useRequestScope(navScope, `${activeFileId ?? ''}|${highlightedPhysical ?? ''}`);

  // 滚动信号重置定时器只在卸载时清理：列表重建（highlightedIndex 变化）不得清除刚设置的 150ms 定时器
  useEffect(
    () => () => {
      if (scrollTimeoutRef.current) {
        clearTimeout(scrollTimeoutRef.current);
        scrollTimeoutRef.current = null;
      }
    },
    [],
  );

  // F2/Shift+F2 快捷键跳转到上/下一个书签（隐藏目标自动展开）
  useEffect(() => {
    const handleF2 = async (e: KeyboardEvent) => {
      if (e.key !== 'F2') return;
      // 文本输入/可编辑控件与已被其他处理器消费的 F2 让位，避免重命名等操作误触书签导航
      if (e.defaultPrevented || isEditableEventTarget(e.target)) return;
      e.preventDefault();

      if (!activeFileId) return;
      const requestFileId = activeFileId;
      const currentPhysical = highlightedPhysical ?? -1;
      const direction = e.shiftKey ? 'prev' : 'next';

      const token = beginRequest(navScope);
      try {
        const targetPhysical = await getNearestBookmarkPhysical(
          requestFileId,
          currentPhysical,
          direction,
        );
        // 等待期间文件切换/组件卸载/监听重建或有更新导航请求：丢弃过期结果
        if (!isRequestCurrent(token) || targetPhysical < 0) return;
        const revealed = await revealPhysicalLine(requestFileId, targetPhysical);
        if (!isRequestCurrent(token) || !revealed || revealed.displayIndex < 0) return;
        layoutObservedRef.current?.(requestFileId, revealed.layout);
        // 清除之前的 timeout，防止快速连续按键时的竞态条件
        if (scrollTimeoutRef.current) {
          clearTimeout(scrollTimeoutRef.current);
        }
        setScrollToIndex(revealed.displayIndex);
        setHighlightedIndex(revealed.displayIndex);
        setHighlightedPhysical?.(targetPhysical);
        scrollTimeoutRef.current = window.setTimeout(() => setScrollToIndex(null), 150);
      } catch (err) {
        if (isRequestCurrent(token)) logger.error('Bookmark', 'Navigation failed:', err);
      }
    };

    window.addEventListener('keydown', handleF2);
    return () => {
      window.removeEventListener('keydown', handleF2);
    };
  }, [
    activeFileId,
    highlightedPhysical,
    setScrollToIndex,
    setHighlightedIndex,
    setHighlightedPhysical,
    navScope,
  ]);
};
