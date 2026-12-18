import { afterEach, describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { act, renderHook, waitFor } from '@testing-library/react';
import { useBookmarkLogic } from './useBookmarkLogic';
import { getNearestBookmarkIndex } from '../bridge_client';

vi.mock('../bridge_client', () => ({
  getNearestBookmarkIndex: vi.fn(),
}));

const baseProps = () => ({
  activeFileId: 'f1',
  highlightedIndex: 2,
  setHighlightedIndex: vi.fn(),
  setScrollToIndex: vi.fn(),
});

function dispatchF2(target: EventTarget, shiftKey = false): KeyboardEvent {
  const event = new KeyboardEvent('keydown', {
    key: 'F2',
    shiftKey,
    bubbles: true,
    cancelable: true,
  });
  act(() => {
    target.dispatchEvent(event);
  });
  return event;
}

describe('useBookmarkLogic F2 快捷键守卫', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.mocked(getNearestBookmarkIndex).mockReset();
  });

  it.each([
    ['input', () => document.createElement('input')],
    ['textarea', () => document.createElement('textarea')],
    ['select', () => document.createElement('select')],
  ])('可编辑控件 %s 聚焦时按 F2 不触发书签导航且不 preventDefault', (_name, create) => {
    vi.mocked(getNearestBookmarkIndex).mockResolvedValue(5);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));
    const el = create();
    document.body.appendChild(el);
    try {
      const event = dispatchF2(el);
      expect(getNearestBookmarkIndex).not.toHaveBeenCalled();
      expect(props.setScrollToIndex).not.toHaveBeenCalled();
      expect(event.defaultPrevented).toBe(false);
    } finally {
      el.remove();
    }
  });

  it('contentEditable 元素内按 F2 不触发书签导航', () => {
    vi.mocked(getNearestBookmarkIndex).mockResolvedValue(5);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));
    const el = document.createElement('div');
    el.contentEditable = 'true';
    Object.defineProperty(el, 'isContentEditable', { value: true });
    document.body.appendChild(el);
    try {
      dispatchF2(el);
      expect(getNearestBookmarkIndex).not.toHaveBeenCalled();
    } finally {
      el.remove();
    }
  });

  it('已被其他处理器 preventDefault 的 F2 不重复触发全局书签导航', () => {
    vi.mocked(getNearestBookmarkIndex).mockResolvedValue(5);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));
    const event = new KeyboardEvent('keydown', {
      key: 'F2',
      bubbles: true,
      cancelable: true,
    });
    event.preventDefault();
    act(() => {
      window.dispatchEvent(event);
    });
    expect(getNearestBookmarkIndex).not.toHaveBeenCalled();
  });

  it('普通区域按 F2 仍跳转下一个/上一个书签', async () => {
    vi.mocked(getNearestBookmarkIndex).mockResolvedValue(5);
    const props = baseProps();
    const { unmount } = renderHook(() => useBookmarkLogic(props));
    const event = dispatchF2(document.body);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => expect(props.setScrollToIndex).toHaveBeenCalledWith(5));
    expect(props.setHighlightedIndex).toHaveBeenCalledWith(5);
    expect(getNearestBookmarkIndex).toHaveBeenCalledWith('f1', 2, 'next');

    dispatchF2(document.body, true);
    await waitFor(() => expect(getNearestBookmarkIndex).toHaveBeenLastCalledWith('f1', 2, 'prev'));
    unmount();
  });

  it('F2 导航更新高亮后仍按 150ms 清除滚动信号，允许重复跳转同一书签', async () => {
    vi.mocked(getNearestBookmarkIndex).mockResolvedValue(5);
    const { result } = renderHook(() => {
      const [highlightedIndex, setHighlightedIndex] = useState<number | null>(2);
      const [scrollToIndex, setScrollToIndex] = useState<number | null>(null);
      useBookmarkLogic({
        activeFileId: 'f1',
        highlightedIndex,
        setHighlightedIndex,
        setScrollToIndex,
      });
      return { highlightedIndex, scrollToIndex };
    });

    const event = dispatchF2(document.body);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => expect(result.current.highlightedIndex).toBe(5));
    expect(result.current.scrollToIndex).toBe(5);

    await waitFor(() => expect(result.current.scrollToIndex).toBeNull(), { timeout: 600 });
  });

  it('切换文件后旧文件 F2 书签导航结果不落到新文件', async () => {
    let resolveTarget: (value: number) => void = () => undefined;
    vi.mocked(getNearestBookmarkIndex)
      .mockReset()
      .mockReturnValueOnce(
        new Promise<number>((resolve) => {
          resolveTarget = resolve;
        }),
      );
    const props = baseProps();
    const { rerender } = renderHook(
      ({ fileId }) => useBookmarkLogic({ ...props, activeFileId: fileId }),
      { initialProps: { fileId: 'f1' as string | null } },
    );
    dispatchF2(document.body);
    rerender({ fileId: 'f2' });
    await act(async () => {
      resolveTarget(5);
      await Promise.resolve();
    });
    expect(props.setScrollToIndex).not.toHaveBeenCalled();
    expect(props.setHighlightedIndex).not.toHaveBeenCalled();
  });

  it('快速连续 F2/Shift+F2 乱序返回时仅应用最新请求结果', async () => {
    const deferred = <T>() => {
      let resolve!: (value: T) => void;
      const promise = new Promise<T>((res) => {
        resolve = res;
      });
      return { promise, resolve };
    };
    const first = deferred<number>();
    const second = deferred<number>();
    vi.mocked(getNearestBookmarkIndex)
      .mockReset()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));

    dispatchF2(document.body);
    dispatchF2(document.body, true);

    await act(async () => {
      second.resolve(2);
      await Promise.resolve();
    });
    expect(props.setScrollToIndex).toHaveBeenLastCalledWith(2);
    expect(props.setHighlightedIndex).toHaveBeenLastCalledWith(2);

    (props.setScrollToIndex as any).mockClear();
    (props.setHighlightedIndex as any).mockClear();
    await act(async () => {
      first.resolve(5);
      await Promise.resolve();
    });
    expect(props.setScrollToIndex).not.toHaveBeenCalled();
    expect(props.setHighlightedIndex).not.toHaveBeenCalled();
  });
});
