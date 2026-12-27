import { useState } from 'react';
import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DisplayLayout } from '../generated/rpc';
import type { FileData } from './useFileManagement';

vi.mock('../bridge_client', () => ({
  revealPhysicalLine: vi.fn(),
  setHiddenRunExpanded: vi.fn(),
  collapseAllHiddenRuns: vi.fn(),
}));

import { collapseAllHiddenRuns, revealPhysicalLine, setHiddenRunExpanded } from '../bridge_client';
import { useDisplayNavigation } from './useDisplayNavigation';

const mockReveal = vi.mocked(revealPhysicalLine);
const mockSetExpanded = vi.mocked(setHiddenRunExpanded);
const mockCollapseAll = vi.mocked(collapseAllHiddenRuns);

function makeFile(id: string, patch: Partial<FileData> = {}): FileData {
  return {
    id,
    name: `${id}.log`,
    size: 100,
    lineCount: 3,
    rawCount: 10,
    displayCount: 3,
    hiddenRunCount: 1,
    expandedRunCount: 0,
    layoutRevision: 1,
    layers: [],
    isBridged: true,
    ...patch,
  };
}

const layout: DisplayLayout = {
  displayLen: 7,
  hiddenRunCount: 2,
  expandedRunCount: 1,
  layoutRevision: 2,
  searchMatchCount: 4,
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

interface SetupOptions {
  activeFileId?: string | null;
  initialFiles?: FileData[];
  highlightedPhysical?: number | null;
  findNextSearchMatch?: (direction: 'next' | 'prev', from: number | null) => Promise<number>;
  handleJumpToLine?: (index: number, total: number, physical?: number | null) => void;
  handleJumpToBookmark?: (
    lineIndex: number,
    onJump: (displayIndex: number, layout: DisplayLayout, physicalIndex: number) => void,
  ) => void | Promise<void>;
  onDisplayLayoutApplied?: (fileId: string, layout: DisplayLayout) => void;
}

function setup(options: SetupOptions = {}) {
  const handleJumpToLine = options.handleJumpToLine ?? vi.fn();
  const setHighlightedIndex = vi.fn();
  const setHighlightedPhysical = vi.fn();
  const findNextSearchMatch = options.findNextSearchMatch ?? vi.fn().mockResolvedValue(-1);
  const handleJumpToBookmark = options.handleJumpToBookmark ?? vi.fn();

  const hook = renderHook(
    (props: { activeFileId: string | null; highlightedPhysical: number | null }) => {
      const [files, setFiles] = useState<FileData[]>(
        options.initialFiles ?? [makeFile('f1'), makeFile('f2', { layoutRevision: 5 })],
      );
      const nav = useDisplayNavigation({
        activeFileId: props.activeFileId,
        setFiles,
        highlightedPhysical: props.highlightedPhysical,
        findNextSearchMatch,
        handleJumpToLine,
        handleJumpToBookmark,
        setHighlightedIndex,
        setHighlightedPhysical,
        onDisplayLayoutApplied: options.onDisplayLayoutApplied,
      });
      return { files, nav };
    },
    {
      initialProps: {
        activeFileId: options.activeFileId === undefined ? 'f1' : options.activeFileId,
        highlightedPhysical: options.highlightedPhysical ?? null,
      },
    },
  );

  return {
    ...hook,
    handleJumpToLine,
    setHighlightedIndex,
    setHighlightedPhysical,
    findNextSearchMatch,
    handleJumpToBookmark,
  };
}

beforeEach(() => {
  mockReveal.mockReset();
  mockSetExpanded.mockReset();
  mockCollapseAll.mockReset();
});

describe('useDisplayNavigation', () => {
  it('applyDisplayLayout 按修订号更新对应文件并忽略倒退', () => {
    const { result } = setup();
    act(() => result.current.nav.applyDisplayLayout('f1', layout));
    expect(result.current.files[0]).toMatchObject({
      displayCount: 7,
      hiddenRunCount: 2,
      expandedRunCount: 1,
      layoutRevision: 2,
    });
    const filesAfter = result.current.files;
    act(() => result.current.nav.applyDisplayLayout('f1', { ...layout, layoutRevision: 1 }));
    expect(result.current.files).toBe(filesAfter);
    act(() => result.current.nav.applyDisplayLayout('f2', { ...layout, layoutRevision: 4 }));
    expect(result.current.files[1].layoutRevision).toBe(5);
  });

  it('revealPhysicalAndJump 展开隐藏段、同步布局并定位物理行', async () => {
    mockReveal.mockResolvedValue({ displayIndex: 4, layout });
    const { result, handleJumpToLine } = setup();
    let jumped = false;
    await act(async () => {
      jumped = await result.current.nav.revealPhysicalAndJump('f1', 6);
    });
    expect(jumped).toBe(true);
    expect(mockReveal).toHaveBeenCalledWith('f1', 6);
    expect(result.current.files[0].layoutRevision).toBe(2);
    expect(handleJumpToLine).toHaveBeenCalledWith(4, 7, 6);

    // 非法输入直接拒绝且不请求宿主
    mockReveal.mockClear();
    await expect(result.current.nav.revealPhysicalAndJump('', 1)).resolves.toBe(false);
    await expect(result.current.nav.revealPhysicalAndJump('f1', -1)).resolves.toBe(false);
    expect(mockReveal).not.toHaveBeenCalled();
  });

  it('revealPhysicalAndJump 处理失败、负显示索引与切换文件后的迟到响应', async () => {
    const { result, handleJumpToLine, rerender } = setup();

    mockReveal.mockResolvedValueOnce(null);
    await expect(result.current.nav.revealPhysicalAndJump('f1', 2)).resolves.toBe(false);

    mockReveal.mockResolvedValueOnce({ displayIndex: -1, layout });
    await expect(result.current.nav.revealPhysicalAndJump('f1', 2)).resolves.toBe(false);
    expect(handleJumpToLine).not.toHaveBeenCalled();

    const pending = deferred<{ displayIndex: number; layout: DisplayLayout } | null>();
    mockReveal.mockReturnValueOnce(pending.promise);
    const promise = result.current.nav.revealPhysicalAndJump('f1', 2);
    rerender({ activeFileId: 'f2', highlightedPhysical: null });
    pending.resolve({ displayIndex: 1, layout });
    await expect(promise).resolves.toBe(false);
    expect(handleJumpToLine).not.toHaveBeenCalled();
  });

  it('后发起的导航请求使先前迟到响应失效', async () => {
    const first = deferred<{ displayIndex: number; layout: DisplayLayout } | null>();
    const second = deferred<{ displayIndex: number; layout: DisplayLayout } | null>();
    mockReveal.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { result, handleJumpToLine } = setup();
    const firstPromise = result.current.nav.revealPhysicalAndJump('f1', 1);
    const secondPromise = result.current.nav.revealPhysicalAndJump('f1', 3);
    first.resolve({ displayIndex: 0, layout });
    await expect(firstPromise).resolves.toBe(false);
    second.resolve({ displayIndex: 5, layout });
    await expect(secondPromise).resolves.toBe(true);
    expect(handleJumpToLine).toHaveBeenCalledTimes(1);
    expect(handleJumpToLine).toHaveBeenCalledWith(5, 7, 3);
  });

  it('折叠/全部折叠后通知布局应用回调以同步有效匹配数', async () => {
    const onDisplayLayoutApplied = vi.fn();
    const { result, rerender } = setup({ onDisplayLayoutApplied });
    mockCollapseAll.mockResolvedValueOnce(layout);
    await act(async () => {
      await result.current.nav.collapseAllHiddenRuns();
    });
    expect(mockCollapseAll).toHaveBeenCalledWith('f1');
    expect(result.current.files[0].layoutRevision).toBe(2);
    expect(onDisplayLayoutApplied).toHaveBeenCalledWith('f1', layout);

    // 失败或无活动文件时静默
    mockCollapseAll.mockResolvedValueOnce(null);
    await act(async () => {
      await result.current.nav.collapseAllHiddenRuns();
    });
    expect(onDisplayLayoutApplied).toHaveBeenCalledTimes(1);
    rerender({ activeFileId: null, highlightedPhysical: null });
    mockCollapseAll.mockClear();
    await result.current.nav.collapseAllHiddenRuns();
    expect(mockCollapseAll).not.toHaveBeenCalled();
  });

  it('toggleHiddenRun 在当前文件上切换并应用布局；无文件或失败时静默', async () => {
    const { result, rerender } = setup();
    mockSetExpanded.mockResolvedValueOnce(layout);
    await act(async () => {
      await result.current.nav.toggleHiddenRun(3, true);
    });
    expect(mockSetExpanded).toHaveBeenCalledWith('f1', 3, true);
    expect(result.current.files[0].displayCount).toBe(7);

    mockSetExpanded.mockResolvedValueOnce(null);
    await act(async () => {
      await result.current.nav.toggleHiddenRun(5, false);
    });
    expect(result.current.files[0].displayCount).toBe(7);

    rerender({ activeFileId: null, highlightedPhysical: null });
    mockSetExpanded.mockClear();
    await result.current.nav.toggleHiddenRun(1, true);
    expect(mockSetExpanded).not.toHaveBeenCalled();
  });

  it('findNextSearchMatchWithJump 解析物理行后自动展开并处理过期结果', async () => {
    const findNextSearchMatch = vi.fn().mockResolvedValue(6);
    mockReveal.mockResolvedValue({ displayIndex: 2, layout });
    const { result, rerender, handleJumpToLine } = setup({
      highlightedPhysical: 1,
      findNextSearchMatch,
    });

    await act(async () => {
      await result.current.nav.findNextSearchMatchWithJump('next');
    });
    expect(findNextSearchMatch).toHaveBeenCalledWith('next', 1);
    expect(mockReveal).toHaveBeenCalledWith('f1', 6);
    expect(handleJumpToLine).toHaveBeenCalledWith(2, 7, 6);

    // 无匹配不打开展开请求
    mockReveal.mockClear();
    findNextSearchMatch.mockResolvedValueOnce(-1);
    await act(async () => {
      await result.current.nav.findNextSearchMatchWithJump('prev');
    });
    expect(mockReveal).not.toHaveBeenCalled();

    // 等待匹配解析期间切换文件：丢弃迟到目标
    let resolveSearch!: (value: number) => void;
    findNextSearchMatch.mockImplementationOnce(
      () => new Promise<number>((resolve) => (resolveSearch = resolve)),
    );
    const pending = result.current.nav.findNextSearchMatchWithJump('next');
    rerender({ activeFileId: 'f2', highlightedPhysical: 1 });
    resolveSearch(4);
    await pending;
    expect(mockReveal).not.toHaveBeenCalled();

    // 无活动文件时直接返回
    rerender({ activeFileId: null, highlightedPhysical: 1 });
    findNextSearchMatch.mockClear();
    await result.current.nav.findNextSearchMatchWithJump('next');
    expect(findNextSearchMatch).not.toHaveBeenCalled();
  });

  it('jumpToPhysical / jumpToLineNumber 通过当前活动文件展开定位', async () => {
    mockReveal.mockResolvedValue({ displayIndex: 3, layout });
    const { result, handleJumpToLine } = setup();
    await act(async () => {
      result.current.nav.jumpToPhysical(8);
    });
    await waitFor(() => expect(mockReveal).toHaveBeenCalledWith('f1', 8));
    await waitFor(() => expect(handleJumpToLine).toHaveBeenCalledWith(3, 7, 8));

    mockReveal.mockClear();
    handleJumpToLine.mockClear();
    await act(async () => {
      result.current.nav.jumpToLineNumber(4);
    });
    await waitFor(() => expect(mockReveal).toHaveBeenCalledWith('f1', 3));
    await waitFor(() => expect(handleJumpToLine).toHaveBeenCalledWith(3, 7, 3));
  });

  it('jumpToBookmarkIndex 展开书签物理行并忽略切换文件后的回调', async () => {
    let capturedOnJump:
      ((displayIndex: number, layout: DisplayLayout, physicalIndex: number) => void) | undefined;
    const handleJumpToBookmark = vi.fn((_lineIndex, onJump) => {
      capturedOnJump = onJump;
    });
    const { result, rerender, handleJumpToLine } = setup({ handleJumpToBookmark });

    act(() => result.current.nav.jumpToBookmarkIndex(9));
    expect(handleJumpToBookmark).toHaveBeenCalledWith(9, expect.any(Function));
    act(() => capturedOnJump?.(2, layout, 9));
    expect(result.current.files[0].layoutRevision).toBe(2);
    expect(handleJumpToLine).toHaveBeenCalledWith(2, 7, 9);

    // 切换文件后迟到回调不触发跳转（仍可按目标文件更新布局）
    handleJumpToLine.mockClear();
    rerender({ activeFileId: 'f2', highlightedPhysical: null });
    act(() => capturedOnJump?.(3, { ...layout, displayLen: 9, layoutRevision: 3 }, 9));
    expect(handleJumpToLine).not.toHaveBeenCalled();

    // 无活动文件时不调用书签跳转
    handleJumpToBookmark.mockClear();
    rerender({ activeFileId: null, highlightedPhysical: null });
    act(() => result.current.nav.jumpToBookmarkIndex(9));
    expect(handleJumpToBookmark).not.toHaveBeenCalled();
  });

  it('selectLine 同步显示行索引与可选物理行号', () => {
    const { result, setHighlightedIndex, setHighlightedPhysical } = setup();
    act(() => result.current.nav.selectLine(3, 12));
    expect(setHighlightedIndex).toHaveBeenCalledWith(3);
    expect(setHighlightedPhysical).toHaveBeenCalledWith(12);

    setHighlightedPhysical.mockClear();
    act(() => result.current.nav.selectLine(4));
    expect(setHighlightedIndex).toHaveBeenLastCalledWith(4);
    expect(setHighlightedPhysical).not.toHaveBeenCalled();
  });
});
