import { describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useGlobalDrag } from './useGlobalDrag';

describe('useGlobalDrag 全局拖拽会话', () => {
  it('mousemove 持续回调，mouseup 结束并移除监听', () => {
    const onMove = vi.fn();
    const onEnd = vi.fn();
    const { result } = renderHook(() => useGlobalDrag());

    result.current.startDrag(window, onMove, onEnd);
    window.dispatchEvent(new MouseEvent('mousemove', { clientX: 10 }));
    window.dispatchEvent(new MouseEvent('mousemove', { clientX: 20 }));
    expect(onMove).toHaveBeenCalledTimes(2);

    window.dispatchEvent(new MouseEvent('mouseup'));
    expect(onEnd).toHaveBeenCalledTimes(1);
    window.dispatchEvent(new MouseEvent('mousemove', { clientX: 30 }));
    expect(onMove).toHaveBeenCalledTimes(2);
  });

  it('拖拽中组件卸载自动移除监听，后续 mousemove 不再回调', () => {
    const onMove = vi.fn();
    const { result, unmount } = renderHook(() => useGlobalDrag());

    result.current.startDrag(document, onMove);
    document.dispatchEvent(new MouseEvent('mousemove', { clientX: 5 }));
    expect(onMove).toHaveBeenCalledTimes(1);

    unmount();
    document.dispatchEvent(new MouseEvent('mousemove', { clientX: 15 }));
    document.dispatchEvent(new MouseEvent('mouseup'));
    expect(onMove).toHaveBeenCalledTimes(1);
  });

  it('重复 startDrag 会先清理上一会话监听', () => {
    const first = vi.fn();
    const second = vi.fn();
    const { result } = renderHook(() => useGlobalDrag());

    result.current.startDrag(window, first);
    result.current.startDrag(window, second);
    window.dispatchEvent(new MouseEvent('mousemove', { clientX: 1 }));
    expect(first).not.toHaveBeenCalled();
    expect(second).toHaveBeenCalledTimes(1);
  });
});
