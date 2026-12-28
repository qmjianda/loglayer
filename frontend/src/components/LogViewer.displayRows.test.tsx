import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(),
  readProcessedLines: vi.fn(),
  setHiddenRunExpanded: vi.fn(),
  revealPhysicalLine: vi.fn(),
}));

import { readDisplayRows } from '../bridge_client';
import { LogViewer } from './LogViewer';

const mockReadDisplayRows = vi.mocked(readDisplayRows);

const originalClientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight');
const originalClientWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientWidth');

function mockViewportSize() {
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get: () => 600,
  });
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', {
    configurable: true,
    get: () => 900,
  });
}

afterEach(() => {
  cleanup();
  mockReadDisplayRows.mockReset();
  if (originalClientHeight) {
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight);
  }
  if (originalClientWidth) {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', originalClientWidth);
  }
});

const layout = {
  displayLen: 4,
  hiddenRunCount: 1,
  expandedRunCount: 0,
  layoutRevision: 7,
};

const rows = [
  { kind: 'fold_placeholder' as const, runStart: 0, runLen: 0 },
  {
    kind: 'line' as const,
    index: 2,
    content: 'ERROR keep first',
    segments: [],
    visualIndex: 0,
    hidden: false,
    fold: { runStart: 3, runLen: 2, expanded: false },
  },
  {
    kind: 'line' as const,
    index: 5,
    content: 'INFO context one',
    segments: [],
    visualIndex: undefined,
    hidden: true,
    fold: undefined,
  },
  {
    kind: 'line' as const,
    index: 8,
    content: 'ERROR keep second',
    segments: [],
    visualIndex: 1,
    hidden: false,
  },
];

describe('LogViewer 显示行窗口与折叠交互', () => {
  it('通过 readDisplayRows 读取视口显示行并渲染前导占位/折叠控件/上下文行', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout: { ...layout, displayLen: 4 },
    });
    const onToggleHiddenRun = vi.fn();
    const onLineClick = vi.fn();

    const { container } = render(
      <LogViewer
        totalLines={4}
        visibleLineCount={2}
        rawLineCount={12}
        layoutRevision={7}
        fileId="f1"
        searchQuery="ERROR"
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onToggleHiddenRun={onToggleHiddenRun}
        onLineClick={onLineClick}
      />,
    );

    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalled());
    const firstCall = mockReadDisplayRows.mock.calls[0];
    expect(firstCall[0]).toBe('f1');
    expect(firstCall[5]).toBe(7);

    const placeholder = await waitFor(() => {
      const node = container.querySelector('.log-fold-placeholder');
      expect(node).toBeTruthy();
      return node as HTMLElement;
    });
    expect(placeholder.textContent).not.toMatch(/行被过滤/);
    fireEvent.click(placeholder);
    expect(onToggleHiddenRun).toHaveBeenCalledWith(0, true);

    const contextRow = await waitFor(() => {
      const node = container.querySelector('.log-row[data-physical-index="5"]');
      expect(node).toBeTruthy();
      return node as HTMLElement;
    });
    expect(contextRow.getAttribute('data-log-context')).toBe('true');
    expect(contextRow.querySelector('.gutter-virtual')?.textContent).toBe('');
    expect(contextRow.querySelector('.log-row-content')?.textContent).toContain('INFO context one');

    const anchor = container.querySelector('.log-row[data-physical-index="2"]') as HTMLElement;
    expect(anchor).toBeTruthy();
    expect(anchor.querySelector('.gutter-virtual')?.textContent).toBe('1');
    const foldButton = anchor.querySelector('.log-row-gutter .log-fold-button') as HTMLElement;
    expect(foldButton).toBeTruthy();
    fireEvent.click(foldButton);
    expect(onToggleHiddenRun).toHaveBeenLastCalledWith(3, true);

    // 点击折叠按钮不能误触发书签/行选择
    expect(onLineClick).not.toHaveBeenCalled();
    expect(container.querySelector('.log-fold-badge')).toBeTruthy();
  });

  it('响应携带更新的布局修订号时通知上层并丢弃旧布局窗口', async () => {
    mockViewportSize();
    const observed = vi.fn();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout: { ...layout, layoutRevision: 9 },
    });
    render(
      <LogViewer
        totalLines={4}
        visibleLineCount={2}
        rawLineCount={12}
        layoutRevision={7}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onDisplayLayoutObserved={observed}
      />,
    );
    await waitFor(() => expect(observed).toHaveBeenCalled());
    expect(observed).toHaveBeenCalledWith({ ...layout, layoutRevision: 9 });
    expect(screen.queryByText('ERROR keep first')).toBeNull();
  });

  it('layoutRevision 变化使显示索引缓存失效并重新拉取', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout,
    });
    const props = {
      totalLines: 4,
      visibleLineCount: 2,
      rawLineCount: 12,
      fileId: 'f1',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
    };
    const { rerender } = render(<LogViewer {...props} layoutRevision={7} />);
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalledTimes(1));

    const nextRows = [
      {
        kind: 'line' as const,
        index: 2,
        content: 'ERROR keep first',
        segments: [],
        visualIndex: 0,
        hidden: false,
        fold: { runStart: 3, runLen: 2, expanded: true },
      },
      ...rows.slice(1),
      {
        kind: 'line' as const,
        index: 3,
        content: 'INFO hidden expanded',
        segments: [],
        hidden: true,
      },
    ];
    mockReadDisplayRows.mockResolvedValue({
      rows: nextRows,
      sessionId: 's1',
      revision: 2,
      layout: { ...layout, displayLen: 5, expandedRunCount: 1, layoutRevision: 8 },
    });
    rerender(<LogViewer {...props} totalLines={5} layoutRevision={8} />);
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(screen.getByText('INFO hidden expanded', { exact: false })).toBeTruthy(),
    );
  });

  it('行点击/双击/Ctrl+Enter 回传物理行号，折叠区域点击不触发书签或选择', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout,
    });
    const onLineClick = vi.fn();
    const onToggleBookmark = vi.fn();
    const { container } = render(
      <LogViewer
        totalLines={4}
        visibleLineCount={2}
        rawLineCount={12}
        layoutRevision={7}
        fileId="f1"
        highlightedIndex={1}
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onLineClick={onLineClick}
        onToggleBookmark={onToggleBookmark}
      />,
    );

    const anchor = await waitFor(() => {
      const node = container.querySelector('.log-row[data-physical-index="2"]');
      expect(node).toBeTruthy();
      return node as HTMLElement;
    });
    const content = anchor.querySelector('.log-row-content') as HTMLElement;
    fireEvent.click(content);
    expect(onLineClick).toHaveBeenLastCalledWith(1, 2);
    fireEvent.doubleClick(content);
    expect(onLineClick).toHaveBeenLastCalledWith(1, 2);
    fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    expect(onLineClick).toHaveBeenLastCalledWith(1, 2);
    expect(onToggleBookmark).not.toHaveBeenCalled();

    // 折叠列空白处不切换书签；gutter 其余区域按物理行号切换书签
    const gutterFold = anchor.querySelector('.gutter-fold') as HTMLElement;
    fireEvent.click(gutterFold);
    expect(onToggleBookmark).not.toHaveBeenCalled();
    const gutterStar = anchor.querySelector('.gutter-star') as HTMLElement;
    fireEvent.click(gutterStar);
    expect(onToggleBookmark).toHaveBeenCalledWith(2);
  });

  it('读取显示行抛错时记录错误且保留重试机会', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockRejectedValue(new Error('rpc boom'));
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { unmount } = render(
      <LogViewer
        totalLines={4}
        visibleLineCount={2}
        rawLineCount={12}
        layoutRevision={7}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
      />,
    );
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalled());
    await waitFor(() => expect(errorSpy).toHaveBeenCalled());
    unmount();
    errorSpy.mockRestore();
  });

  it('显示窗口存在缺口时通过补拉补齐，空响应不落缓存', async () => {
    mockViewportSize();
    const makeRow = (index: number) => ({
      kind: 'line' as const,
      index,
      content: `line ${index}`,
      segments: [],
      visualIndex: index,
      hidden: false,
      fold: null,
      rowStyle: null,
    });
    const gapLayout = {
      displayLen: 100,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 7,
    };
    let windowCalls = 0;
    mockReadDisplayRows.mockImplementation(async (_fileId, start, count) => {
      if (start === 0) {
        windowCalls += 1;
        const rowsWithHole = Array.from({ length: count }, (_, offset) =>
          offset === 1 || offset === 2 ? null : makeRow(start + offset),
        );
        return {
          rows: rowsWithHole,
          sessionId: 's1',
          revision: 1,
          layout: gapLayout,
        };
      }
      if (start === 1 && windowCalls === 1) {
        // 首次补拉返回 null：不得标记该区间已补齐
        return null;
      }
      return {
        rows: Array.from({ length: count }, (_, offset) => makeRow(start + offset)),
        sessionId: 's1',
        revision: 1,
        layout: gapLayout,
      };
    });
    const { unmount } = render(
      <LogViewer
        totalLines={100}
        visibleLineCount={100}
        rawLineCount={100}
        layoutRevision={7}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
      />,
    );
    await waitFor(() => expect(mockReadDisplayRows.mock.calls.length).toBeGreaterThanOrEqual(2));
    expect(mockReadDisplayRows.mock.calls[1].slice(1, 3)).toEqual([1, 2]);
    unmount();
  });

  it('补拉响应携带新布局时通知上层并丢弃结果', async () => {
    mockViewportSize();
    const makeRow = (index: number) => ({
      kind: 'line' as const,
      index,
      content: `line ${index}`,
      segments: [],
      visualIndex: index,
      hidden: false,
      fold: null,
      rowStyle: null,
    });
    const gapLayout = {
      displayLen: 100,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 7,
    };
    const observed = vi.fn();
    mockReadDisplayRows.mockImplementation(async (_fileId, start, count) => {
      if (start === 0) {
        return {
          rows: Array.from({ length: count }, (_, offset) =>
            offset === 1 || offset === 2 ? null : makeRow(start + offset),
          ),
          sessionId: 's1',
          revision: 1,
          layout: gapLayout,
        };
      }
      return {
        rows: Array.from({ length: count }, (_, offset) => makeRow(start + offset)),
        sessionId: 's1',
        revision: 1,
        layout: { ...gapLayout, layoutRevision: 8 },
      };
    });
    render(
      <LogViewer
        totalLines={100}
        visibleLineCount={100}
        rawLineCount={100}
        layoutRevision={7}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onDisplayLayoutObserved={observed}
      />,
    );
    await waitFor(() => expect(observed).toHaveBeenCalled());
    expect(observed).toHaveBeenCalledWith({ ...gapLayout, layoutRevision: 8 });
  });

  it('监视追加待处理行时保留回到末尾按钮，点击后清零', async () => {
    mockViewportSize();
    const makeRow = (index: number) => ({
      kind: 'line' as const,
      index,
      content: `line ${index}`,
      segments: [],
      visualIndex: index,
      hidden: false,
      fold: null,
      rowStyle: null,
    });
    const baseLayout = {
      displayLen: 3,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 0,
    };
    mockReadDisplayRows.mockResolvedValue({
      rows: [makeRow(0), makeRow(1), makeRow(2)],
      sessionId: 's1',
      revision: 1,
      layout: baseLayout,
    });
    const watchBase = {
      fileId: 'f1',
      sessionId: 's1',
      revision: 1,
      sequence: 1,
      generation: 1,
      appendedTotal: 0,
      state: 'ready' as const,
      change: 'unchanged',
      rawLineCount: 3,
      lineCount: 3,
      matchCount: 3,
      displayLayout: baseLayout,
      size: 20,
    };
    const props = {
      totalLines: 3,
      visibleLineCount: 3,
      rawLineCount: 3,
      layoutRevision: 0,
      fileId: 'f1',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
      watching: true,
      isActive: true,
    };
    const { rerender, getByRole } = render(<LogViewer {...props} watchStatus={watchBase} />);
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalled());
    rerender(
      <LogViewer
        {...props}
        rawLineCount={4}
        watchStatus={{
          ...watchBase,
          revision: 2,
          sequence: 2,
          appendedTotal: 1,
          rawLineCount: 4,
          size: 21,
        }}
      />,
    );
    const jump = await waitFor(() => getByRole('button', { name: '回到末尾' }));
    fireEvent.click(jump);
    await waitFor(() => expect(screen.queryByRole('button', { name: '回到末尾' })).toBeNull());
  });

  it('读取返回 null 时自动重试，恢复后渲染行不永久空白', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValueOnce(null).mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout,
    });
    const { container } = render(
      <LogViewer
        totalLines={4}
        visibleLineCount={2}
        rawLineCount={12}
        layoutRevision={7}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
      />,
    );
    await waitFor(() => expect(mockReadDisplayRows.mock.calls.length).toBeGreaterThanOrEqual(2), {
      timeout: 3000,
    });
    await waitFor(() =>
      expect(container.querySelector('.log-row[data-physical-index="2"]')).toBeTruthy(),
    );
  });

  it('展开段数量未变的计划刷新保留已渲染行，避免大文件空白闪烁', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout,
    });
    const props = {
      totalLines: 4,
      visibleLineCount: 2,
      rawLineCount: 12,
      expandedRunCount: 0,
      fileId: 'f1',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
    };
    const { rerender, container } = render(<LogViewer {...props} layoutRevision={7} />);
    await waitFor(() =>
      expect(container.querySelector('.log-row[data-physical-index="2"]')).toBeTruthy(),
    );

    let resolvePending: (value: Awaited<ReturnType<typeof readDisplayRows>>) => void = () => {};
    mockReadDisplayRows.mockReturnValueOnce(
      new Promise((resolve) => {
        resolvePending = resolve;
      }),
    );
    rerender(<LogViewer {...props} layoutRevision={8} />);
    // 新窗口在途期间旧行仍保留，不被清空为空白
    expect(container.querySelector('.log-row[data-physical-index="2"]')).toBeTruthy();
    resolvePending({
      rows,
      sessionId: 's1',
      revision: 2,
      layout: { ...layout, layoutRevision: 8 },
    });
    await waitFor(() => expect(mockReadDisplayRows.mock.calls.length).toBeGreaterThanOrEqual(2));
  });

  it('切换 fileId 时重建显示行缓存', async () => {
    mockViewportSize();
    mockReadDisplayRows.mockResolvedValue({
      rows,
      sessionId: 's1',
      revision: 2,
      layout,
    });
    const props = {
      totalLines: 4,
      visibleLineCount: 2,
      rawLineCount: 12,
      layoutRevision: 7,
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
    };
    const { rerender } = render(<LogViewer {...props} fileId="f1" />);
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalled());
    rerender(<LogViewer {...props} fileId="f2" />);
    await waitFor(() =>
      expect(mockReadDisplayRows.mock.calls.some((call) => call[0] === 'f2')).toBe(true),
    );
  });
});
