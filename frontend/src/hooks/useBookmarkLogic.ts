import { logger } from '../utils/logger';
import { useEffect, useRef } from 'react';
import { getNearestBookmarkIndex } from '../bridge_client';
import { isEditableEventTarget } from '../utils/keyboard';

interface UseBookmarkLogicProps {
  activeFileId: string | null;
  highlightedIndex: number | null;
  setHighlightedIndex: (index: number | null) => void;
  setScrollToIndex: (index: number | null) => void;
}

export const useBookmarkLogic = ({
  activeFileId,
  highlightedIndex,
  setHighlightedIndex,
  setScrollToIndex,
}: UseBookmarkLogicProps) => {
  const scrollTimeoutRef = useRef<number | null>(null);
  // 导航请求序号：快速连续 F2/Shift+F2 时只应用最新请求结果
  const navSeqRef = useRef(0);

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

  // F2/Shift+F2 快捷键跳转到上/下一个书签
  useEffect(() => {
    let cancelled = false;
    const handleF2 = async (e: KeyboardEvent) => {
      if (e.key !== 'F2') return;
      // 文本输入/可编辑控件与已被其他处理器消费的 F2 让位，避免重命名等操作误触书签导航
      if (e.defaultPrevented || isEditableEventTarget(e.target)) return;
      e.preventDefault();

      if (!activeFileId) return;
      const currentIdx = highlightedIndex ?? 0;
      const direction = e.shiftKey ? 'prev' : 'next';

      const seq = ++navSeqRef.current;
      try {
        const targetIdx = await getNearestBookmarkIndex(activeFileId, currentIdx, direction);
        // 等待期间文件切换/组件卸载/监听重建或有更新导航请求：丢弃过期结果
        if (cancelled || seq !== navSeqRef.current || targetIdx < 0) return;
        // 清除之前的 timeout，防止快速连续按键时的竞态条件
        if (scrollTimeoutRef.current) {
          clearTimeout(scrollTimeoutRef.current);
        }
        setScrollToIndex(targetIdx);
        setHighlightedIndex(targetIdx);
        scrollTimeoutRef.current = window.setTimeout(() => setScrollToIndex(null), 150);
      } catch (err) {
        logger.error('Bookmark', 'Navigation failed:', err);
      }
    };

    window.addEventListener('keydown', handleF2);
    return () => {
      cancelled = true;
      window.removeEventListener('keydown', handleF2);
    };
  }, [activeFileId, highlightedIndex, setScrollToIndex, setHighlightedIndex]);
};
