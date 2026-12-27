import { useEffect, useState } from 'react';
import { visualToPhysicalIndex } from '../bridge_client';

/**
 * 将当前高亮的可视行索引解析为 0-based 物理行号。
 *
 * 过滤视图下 highlightedIndex 是可见行序号，而状态栏当前行与跳转框预填必须显示
 * 物理行号；切换文件/取消高亮/视图版本变化时重新解析，并丢弃过期异步结果。
 */
export function useHighlightedPhysicalLine(
  activeFileId: string | null,
  highlightedIndex: number | null,
  viewRevision: string | number,
): number | null {
  const [physicalLine, setPhysicalLine] = useState<number | null>(null);

  useEffect(() => {
    if (!activeFileId || highlightedIndex === null) {
      setPhysicalLine(null);
      return;
    }
    let cancelled = false;
    void visualToPhysicalIndex(activeFileId, highlightedIndex).then((physical) => {
      if (cancelled) return;
      setPhysicalLine(physical >= 0 ? physical : null);
    });
    return () => {
      cancelled = true;
    };
  }, [activeFileId, highlightedIndex, viewRevision]);

  return physicalLine;
}
