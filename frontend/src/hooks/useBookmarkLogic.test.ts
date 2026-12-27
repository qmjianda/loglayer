import { afterEach, describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { act, renderHook, waitFor } from '@testing-library/react';
import { useBookmarkLogic } from './useBookmarkLogic';
import { getNearestBookmarkPhysical, revealPhysicalLine } from '../bridge_client';

vi.mock('../bridge_client', () => ({
  getNearestBookmarkPhysical: vi.fn(),
  revealPhysicalLine: vi.fn(),
}));

const layout = {
  displayLen: 10,
  hiddenRunCount: 1,
  expandedRunCount: 1,
  layoutRevision: 4,
};

const baseProps = () => ({
  activeFileId: 'f1',
  highlightedPhysical: 2,
  setHighlightedIndex: vi.fn(),
  setHighlightedPhysical: vi.fn(),
  setScrollToIndex: vi.fn(),
  onDisplayLayoutObserved: vi.fn(),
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
    vi.mocked(getNearestBookmarkPhysical).mockReset();
    vi.mocked(revealPhysicalLine).mockReset();
  });

  it.each([
    ['input', () => document.createElement('input')],
    ['textarea', () => document.createElement('textarea')],
    ['select', () => document.createElement('select')],
  ])('可编辑控件 %s 聚焦时按 F2 不触发书签导航且不 preventDefault', (_name, create) => {
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(5);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));
    const el = create();
    document.body.appendChild(el);
    try {
      const event = dispatchF2(el);
      expect(getNearestBookmarkPhysical).not.toHaveBeenCalled();
      expect(props.setScrollToIndex).not.toHaveBeenCalled();
      expect(event.defaultPrevented).toBe(false);
    } finally {
      el.remove();
    }
  });

  it('contentEditable 元素内按 F2 不触发书签导航', () => {
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(5);
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));
    const el = document.createElement('div');
    el.contentEditable = 'true';
    Object.defineProperty(el, 'isContentEditable', { value: true });
    document.body.appendChild(el);
    try {
      dispatchF2(el);
      expect(getNearestBookmarkPhysical).not.toHaveBeenCalled();
    } finally {
      el.remove();
    }
  });

  it('已被其他处理器 preventDefault 的 F2 不重复触发全局书签导航', () => {
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(5);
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
    expect(getNearestBookmarkPhysical).not.toHaveBeenCalled();
  });

  it('普通区域按 F2 仍跳转下一/上一个书签并自动展开隐藏行', async () => {
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(8);
    vi.mocked(revealPhysicalLine).mockResolvedValue({ displayIndex: 5, layout });
    const props = baseProps();
    const { unmount } = renderHook(() => useBookmarkLogic(props));
    const event = dispatchF2(document.body);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => expect(props.setScrollToIndex).toHaveBeenCalledWith(5));
    expect(props.setHighlightedIndex).toHaveBeenCalledWith(5);
    expect(props.setHighlightedPhysical).toHaveBeenCalledWith(8);
    expect(props.onDisplayLayoutObserved).toHaveBeenCalledWith('f1', layout);
    expect(getNearestBookmarkPhysical).toHaveBeenCalledWith('f1', 2, 'next');
    expect(revealPhysicalLine).toHaveBeenCalledWith('f1', 8);

    dispatchF2(document.body, true);
    await waitFor(() =>
      expect(getNearestBookmarkPhysical).toHaveBeenLastCalledWith('f1', 2, 'prev'),
    );
    unmount();
  });

  it('F2 导航更新高亮后仍按 150ms 清除滚动信号，允许重复跳转同一书签', async () => {
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(8);
    vi.mocked(revealPhysicalLine).mockResolvedValue({ displayIndex: 5, layout });
    const { result } = renderHook(() => {
      const [highlightedIndex, setHighlightedIndex] = useState<number | null>(2);
      const [scrollToIndex, setScrollToIndex] = useState<number | null>(null);
      const [highlightedPhysical, setHighlightedPhysical] = useState<number | null>(2);
      useBookmarkLogic({
        activeFileId: 'f1',
        highlightedPhysical,
        setHighlightedIndex,
        setHighlightedPhysical,
        setScrollToIndex,
      });
      return { highlightedIndex, scrollToIndex, highlightedPhysical };
    });

    const event = dispatchF2(document.body);
    expect(event.defaultPrevented).toBe(true);
    await waitFor(() => expect(result.current.highlightedIndex).toBe(5));
    expect(result.current.scrollToIndex).toBe(5);
    expect(result.current.highlightedPhysical).toBe(8);

    await waitFor(() => expect(result.current.scrollToIndex).toBeNull(), { timeout: 600 });
  });

  it('切换文件后旧文件 F2 书签导航结果不落到新文件', async () => {
    let resolveTarget: (value: number) => void = () => undefined;
    vi.mocked(getNearestBookmarkPhysical)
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

  it('展开请求期间切换文件时迟到响应不应用', async () => {
    let resolveReveal: (value: { displayIndex: number; layout: typeof layout }) => void = () =>
      undefined;
    vi.mocked(getNearestBookmarkPhysical).mockResolvedValue(5);
    vi.mocked(revealPhysicalLine).mockReturnValueOnce(
      new Promise((resolve) => {
        resolveReveal = resolve;
      }),
    );
    const props = baseProps();
    const { rerender } = renderHook(
      ({ fileId }) => useBookmarkLogic({ ...props, activeFileId: fileId }),
      { initialProps: { fileId: 'f1' as string | null } },
    );
    dispatchF2(document.body);
    await waitFor(() => expect(revealPhysicalLine).toHaveBeenCalled());
    rerender({ fileId: 'f2' });
    await act(async () => {
      resolveReveal({ displayIndex: 5, layout });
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
    vi.mocked(getNearestBookmarkPhysical)
      .mockReset()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    vi.mocked(revealPhysicalLine).mockResolvedValue({ displayIndex: 2, layout });
    const props = baseProps();
    renderHook(() => useBookmarkLogic(props));

    dispatchF2(document.body);
    dispatchF2(document.body, true);

    await act(async () => {
      second.resolve(7);
      await Promise.resolve();
    });
    await waitFor(() => expect(props.setScrollToIndex).toHaveBeenLastCalledWith(2));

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
