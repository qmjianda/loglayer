import { useState, useEffect } from 'react';

/**
 * 统一搜索防抖（perf-deepening / search-debounce D5）
 *
 * 返回 value 的防抖副本：初始立即返回当前值；
 * 之后每次 value 变化重置定时器，仅在停止变化 delayMs 后才更新为最新值。
 * `resetKey` 变化（如切换搜索面板）时立即采用新值，避免把上一上下文的防抖值
 * 带入新面板并误判为一次新搜索。
 * 所有搜索入口（侧边栏 SearchPanel / Ctrl+F find widget）统一经此单层防抖触发后端搜索。
 */
export const SEARCH_DEBOUNCE_MS = 250;

export function useDebouncedValue<T>(value: T, delayMs: number, resetKey?: unknown): T {
  const [state, setState] = useState<{ key: unknown; value: T }>(() => ({
    key: resetKey,
    value,
  }));
  const reset = state.key !== resetKey;

  useEffect(() => {
    if (reset) {
      setState({ key: resetKey, value });
      return;
    }
    const timer = setTimeout(() => {
      setState((prev) =>
        prev.key === resetKey && Object.is(prev.value, value) ? prev : { key: resetKey, value },
      );
    }, delayMs);
    return () => clearTimeout(timer);
  }, [value, delayMs, resetKey, reset]);

  return reset ? value : state.value;
}
