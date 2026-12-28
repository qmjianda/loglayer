import { useEffect, useState, type RefObject } from 'react';

/**
 * 弹出菜单焦点归还：
 * - 挂载时记录打开前的焦点元素；无有效焦点（body/html/null）时退回 fallbackTarget；
 * - 卸载时若焦点未被移到容器外其他可交互元素（如外部点击另一个按钮），归还焦点。
 *
 * 弹窗根组件需仅在打开时挂载（条件渲染），本 Hook 才能正确捕获打开前焦点。
 */
export function useFocusReturn(
  containerRef?: RefObject<HTMLElement | null>,
  fallbackTarget?: HTMLElement | null,
): void {
  const [restoreTarget] = useState<HTMLElement | null>(() => {
    if (typeof document === 'undefined') return null;
    const active = document.activeElement;
    if (
      active instanceof HTMLElement &&
      active !== document.body &&
      active !== document.documentElement
    ) {
      return active;
    }
    return fallbackTarget ?? null;
  });

  useEffect(
    () => () => {
      if (!restoreTarget?.isConnected) return;
      const active = document.activeElement;
      const container = containerRef?.current ?? null;
      const focusedOutside =
        active instanceof HTMLElement &&
        active.isConnected &&
        active !== restoreTarget &&
        active !== document.body &&
        active !== document.documentElement &&
        !(container && container.contains(active));
      if (!focusedOutside) restoreTarget.focus();
    },
    [containerRef, restoreTarget],
  );
}
