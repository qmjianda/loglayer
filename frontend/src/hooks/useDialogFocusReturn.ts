import { useCallback, useRef } from 'react';

/**
 * 受控 Radix Dialog 的焦点归还辅助。
 *
 * Radix Dialog 默认只在使用 Dialog.Trigger 时归还焦点；本应用由全局状态/快捷键控制弹窗开关，
 * 因此在打开时记录当前焦点元素，关闭时显式归还。
 */
export function useDialogFocusReturn() {
  const returnFocusRef = useRef<HTMLElement | null>(null);

  const captureReturnFocus = useCallback(() => {
    const active = document.activeElement;
    if (active instanceof HTMLElement && active !== document.body) {
      returnFocusRef.current = active;
    }
  }, []);

  const handleCloseAutoFocus = useCallback((event: Event) => {
    event.preventDefault();
    const target = returnFocusRef.current;
    returnFocusRef.current = null;
    if (target && target.isConnected) {
      target.focus();
    }
  }, []);

  return { captureReturnFocus, handleCloseAutoFocus };
}
