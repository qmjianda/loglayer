import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook, waitFor } from '@testing-library/react';

vi.mock('../bridge_client', () => ({
  getBookmarks: vi.fn(),
  getBookmarkEntries: vi.fn(),
  toggleBookmark: vi.fn(),
  updateBookmarkComment: vi.fn(),
  clearBookmarks: vi.fn(),
  getLinesByIndices: vi.fn(),
  revealPhysicalLine: vi.fn(),
}));

import {
  getBookmarks,
  getBookmarkEntries,
  getLinesByIndices,
  revealPhysicalLine,
  toggleBookmark,
  updateBookmarkComment,
} from '../bridge_client';
import { invalidateBookmarkCache, useBookmarks } from './useBookmarks';

const getBookmarksMock = getBookmarks as ReturnType<typeof vi.fn>;
const getBookmarkEntriesMock = getBookmarkEntries as ReturnType<typeof vi.fn>;
const getLinesMock = getLinesByIndices as ReturnType<typeof vi.fn>;
const revealPhysicalMock = revealPhysicalLine as ReturnType<typeof vi.fn>;
const toggleBookmarkMock = toggleBookmark as ReturnType<typeof vi.fn>;
const updateBookmarkCommentMock = updateBookmarkComment as ReturnType<typeof vi.fn>;

const displayLayout = {
  displayLen: 10,
  hiddenRunCount: 1,
  expandedRunCount: 1,
  layoutRevision: 3,
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

afterEach(() => {
  invalidateBookmarkCache('A');
  invalidateBookmarkCache('B');
  getBookmarksMock.mockReset();
  getBookmarkEntriesMock.mockReset();
  getBookmarkEntriesMock.mockResolvedValue(undefined);
  getLinesMock.mockReset();
  getLinesMock.mockResolvedValue([]);
  revealPhysicalMock.mockReset();
  toggleBookmarkMock.mockReset();
  updateBookmarkCommentMock.mockReset();
});

describe('useBookmarks 请求竞态', () => {
  it('同一文件重复刷新乱序返回时旧响应不覆盖新结果', async () => {
    const first = deferred<Record<number, string>>();
    const second = deferred<Record<number, string>>();
    getBookmarksMock.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);

    const { result } = renderHook(() => useBookmarks('A'));
    await waitFor(() => expect(getBookmarksMock).toHaveBeenCalledTimes(1));

    act(() => {
      result.current.refresh();
    });
    await waitFor(() => expect(getBookmarksMock).toHaveBeenCalledTimes(2));

    await act(async () => {
      second.resolve({ 2: 'new' });
    });
    await waitFor(() => expect(result.current.bookmarks).toEqual({ 2: 'new' }));

    await act(async () => {
      first.resolve({ 1: 'old' });
    });
    expect(result.current.bookmarks).toEqual({ 2: 'new' });
  });

  it('切换文件后旧请求 finally 不提前关闭新文件加载态', async () => {
    const a = deferred<Record<number, string>>();
    const b = deferred<Record<number, string>>();
    getBookmarksMock.mockImplementation((fileId: string) =>
      fileId === 'A' ? a.promise : b.promise,
    );

    const { result, rerender } = renderHook(({ id }) => useBookmarks(id), {
      initialProps: { id: 'A' as string | null },
    });
    await waitFor(() => expect(result.current.isLoading).toBe(true));

    rerender({ id: 'B' });
    await waitFor(() => expect(getBookmarksMock).toHaveBeenCalledWith('B'));

    await act(async () => {
      a.resolve({ 1: 'from-a' });
    });
    expect(result.current.isLoading).toBe(true);
    expect(result.current.bookmarks).toEqual({});

    await act(async () => {
      b.resolve({ 2: 'from-b' });
    });
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.bookmarks).toEqual({ 2: 'from-b' });
  });

  it('切换到 null 文件清空状态并关闭加载态，旧请求迟到不写入', async () => {
    const a = deferred<Record<number, string>>();
    getBookmarksMock.mockReturnValueOnce(a.promise);

    const { result, rerender } = renderHook(({ id }) => useBookmarks(id), {
      initialProps: { id: 'A' as string | null },
    });
    await waitFor(() => expect(result.current.isLoading).toBe(true));

    rerender({ id: null });
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.bookmarks).toEqual({});

    await act(async () => {
      a.resolve({ 1: 'late' });
    });
    expect(result.current.bookmarks).toEqual({});
    expect(result.current.isLoading).toBe(false);
  });

  it('旧文件迟到响应不覆盖新文件书签', async () => {
    const a = deferred<Record<number, string>>();
    const b = deferred<Record<number, string>>();
    getBookmarksMock.mockImplementation((fileId: string) =>
      fileId === 'A' ? a.promise : b.promise,
    );

    const { result, rerender } = renderHook(({ id }) => useBookmarks(id), {
      initialProps: { id: 'A' as string | null },
    });
    await waitFor(() => expect(result.current.isLoading).toBe(true));

    rerender({ id: 'B' });
    await act(async () => {
      b.resolve({ 2: 'from-b' });
    });
    await waitFor(() => expect(result.current.bookmarks).toEqual({ 2: 'from-b' }));

    await act(async () => {
      a.resolve({ 1: 'from-a' });
    });
    expect(result.current.bookmarks).toEqual({ 2: 'from-b' });
  });

  it('从已加载文件切到未缓存文件时立即清空旧书签，避免跨文件书签标记泄漏', async () => {
    getBookmarksMock.mockResolvedValueOnce({ 1: 'from-a' });
    const b = deferred<Record<number, string>>();
    getBookmarksMock.mockImplementationOnce(() => b.promise);

    const { result, rerender } = renderHook(({ id }) => useBookmarks(id), {
      initialProps: { id: 'A' as string | null },
    });
    await waitFor(() => expect(result.current.bookmarks).toEqual({ 1: 'from-a' }));

    rerender({ id: 'B' });
    await waitFor(() => expect(getBookmarksMock).toHaveBeenCalledWith('B'));
    expect(result.current.bookmarks).toEqual({});
    expect(result.current.previews).toEqual({});

    await act(async () => {
      b.resolve({ 4: 'b-comment' });
    });
    await waitFor(() => expect(result.current.bookmarks).toEqual({ 4: 'b-comment' }));
  });

  it('切换文件后旧文件书签跳转请求迟到不触发新文件滚动', async () => {
    getBookmarksMock.mockResolvedValue({});
    const jump = deferred<{ displayIndex: number; layout: typeof displayLayout }>();
    revealPhysicalMock.mockReturnValueOnce(jump.promise);

    const { result, rerender } = renderHook(({ id }) => useBookmarks(id), {
      initialProps: { id: 'A' as string | null },
    });
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    const onJump = vi.fn();
    let promise: Promise<void> = Promise.resolve();
    act(() => {
      promise = result.current.jumpTo(1, onJump);
    });

    rerender({ id: 'B' });
    await act(async () => {
      jump.resolve({ displayIndex: 5, layout: displayLayout });
      await promise;
    });
    expect(onJump).not.toHaveBeenCalled();
  });

  it('同文件书签跳转通过宿主展开隐藏段并回传显示索引/布局/物理行', async () => {
    getBookmarksMock.mockResolvedValue({});
    revealPhysicalMock.mockResolvedValueOnce({ displayIndex: 5, layout: displayLayout });

    const { result } = renderHook(() => useBookmarks('A'));
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    const onJump = vi.fn();
    await act(async () => {
      await result.current.jumpTo(1, onJump);
    });
    expect(revealPhysicalMock).toHaveBeenCalledWith('A', 1);
    expect(onJump).toHaveBeenCalledWith(5, displayLayout, 1);
  });

  it('读取内容锚点并暴露悬空书签（记录与注释保留）', async () => {
    getBookmarkEntriesMock.mockResolvedValue([
      {
        lineIndex: 3,
        comment: '检查超时',
        anchor: {
          sourceId: 'src-a',
          sourceVersion: {
            sourceId: 'src-a',
            generation: 1,
            size: 10,
            fingerprint: 'fp',
            encoding: 'utf-8',
            cutoffBytes: null,
          },
          byteStart: 4,
          byteEnd: 8,
          quoteHash: 'abcd',
          quote: 'WARN',
          contextBefore: '',
          contextAfter: '',
          dangling: true,
        },
      },
      { lineIndex: 5, comment: '', anchor: null },
    ]);

    const { result } = renderHook(() => useBookmarks('A'));

    await waitFor(() => expect(result.current.bookmarks).toEqual({ 3: '检查超时', 5: '' }));
    expect(result.current.danglingBookmarks).toEqual({ 3: true });
    expect(result.current.bookmarkAnchors[3]?.quote).toBe('WARN');
  });

  it('invalidateBookmarkCache 清除某文件缓存后重新挂载不展示旧值并重新请求', async () => {
    getBookmarksMock.mockResolvedValueOnce({ 1: 'cached' });
    const first = renderHook(() => useBookmarks('A'));
    await waitFor(() => expect(first.result.current.bookmarks).toEqual({ 1: 'cached' }));
    first.unmount();
    invalidateBookmarkCache('A');

    const pending = deferred<Record<number, string>>();
    getBookmarksMock.mockReturnValueOnce(pending.promise);
    const second = renderHook(() => useBookmarks('A'));
    await waitFor(() => expect(getBookmarksMock).toHaveBeenCalledTimes(2));
    expect(second.result.current.bookmarks).toEqual({});

    await act(async () => {
      pending.resolve({ 2: 'fresh' });
    });
    await waitFor(() => expect(second.result.current.bookmarks).toEqual({ 2: 'fresh' }));
  });

  it('非法行索引不触发书签写入请求，也不污染乐观状态', async () => {
    getBookmarksMock.mockResolvedValue({});
    const { result } = renderHook(() => useBookmarks('A'));
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    await act(async () => {
      await result.current.toggle(undefined as unknown as number);
      await result.current.toggle(Number.NaN);
      await result.current.toggle(-1);
      await result.current.toggle(1.5);
      await result.current.updateComment(undefined as unknown as number, 'bad');
      await result.current.updateComment(-2, 'bad');
      await result.current.jumpTo(Number.NaN, vi.fn());
    });

    expect(toggleBookmarkMock).not.toHaveBeenCalled();
    expect(updateBookmarkCommentMock).not.toHaveBeenCalled();
    expect(revealPhysicalMock).not.toHaveBeenCalled();
    expect(result.current.bookmarks).toEqual({});
  });
});
