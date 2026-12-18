import { useCallback, useEffect, useRef } from 'react';

export type GlobalDragTarget = Document | Window;

/**
 * 全局拖拽会话：统一管理 mousemove/mouseup 监听。
 *
 * 组件卸载时自动移除在途监听，避免拖拽过程中面板关闭/卸载导致
 * window/document 监听器泄漏与后续 setState。
 */
export function useGlobalDrag() {
  const cleanupRef = useRef<(() => void) | null>(null);

  const endDrag = useCallback(() => {
    cleanupRef.current?.();
    cleanupRef.current = null;
  }, []);

  const startDrag = useCallback(
    (
      target: GlobalDragTarget,
      onMove: (e: MouseEvent) => void,
      onEnd?: (e: MouseEvent) => void,
    ) => {
      endDrag();
      const handleMove = (e: MouseEvent) => onMove(e);
      const handleUp = (e: MouseEvent) => {
        stop();
        onEnd?.(e);
      };
      const stop = () => {
        target.removeEventListener('mousemove', handleMove as EventListener);
        target.removeEventListener('mouseup', handleUp as EventListener);
        cleanupRef.current = null;
      };
      cleanupRef.current = stop;
      target.addEventListener('mousemove', handleMove as EventListener);
      target.addEventListener('mouseup', handleUp as EventListener);
    },
    [endDrag],
  );

  useEffect(() => endDrag, [endDrag]);

  return { startDrag, endDrag };
}
