import { useCallback, useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';

/**
 * 浮层键盘与焦点收口：
 * - 容器内任意控件按 Escape 统一关闭并拦截冒泡，避免触发全局两段式 Escape（清空搜索/收起查找条）；
 * - 打开前焦点位于可聚焦元素时，关闭卸载后把焦点归还到该触发元素。
 */
export function usePopoverDismiss(onClose: () => void) {
  // 在首次渲染时记录触发元素；挂载后的 autoFocus 会影响 document.activeElement，不能再延迟读取。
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
    return null;
  });
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(
    () => () => {
      if (restoreTarget?.isConnected) {
        restoreTarget.focus();
      }
    },
    [restoreTarget],
  );

  const onKeyDown = useCallback((event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    onCloseRef.current();
  }, []);

  return { onKeyDown };
}
