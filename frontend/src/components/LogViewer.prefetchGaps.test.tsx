import React from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, render, waitFor } from '@testing-library/react';

const { readDisplayRowsMock, rowState } = vi.hoisted(() => ({
  readDisplayRowsMock: vi.fn(),
  rowState: {
    renders: new Map<number, number>(),
    lineRefs: new Map<number, unknown>(),
    content: new Map<number, string>(),
  },
}));

vi.mock('../bridge_client', () => ({
  readDisplayRows: readDisplayRowsMock,
  readProcessedLines: vi.fn(),
  setHiddenRunExpanded: vi.fn(),
  revealPhysicalLine: vi.fn(),
}));

vi.mock('./logViewer/LogRow', async () => {
  const ReactModule = await import('react');
  interface MockLogRowProps {
    index: number;
    line?: { content?: string } | string | null;
  }
  const MockLogRow = ReactModule.memo(function MockLogRow(props: MockLogRowProps) {
    const index = props.index;
    rowState.renders.set(index, (rowState.renders.get(index) ?? 0) + 1);
    if (props.line !== undefined) rowState.lineRefs.set(index, props.line);
    const content =
      props.line && typeof props.line === 'object' ? String(props.line.content ?? '') : '';
    rowState.content.set(index, content);
    return ReactModule.createElement(
      'div',
      { className: 'mock-log-row', 'data-log-index': index },
      content,
    );
  });
  return { LogRow: MockLogRow };
});

import { LogViewer } from './LogViewer';

const SEARCH_CONFIG = { regex: false, caseSensitive: false, wholeWord: false };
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

function defaultLayout(layoutRevision = 7, displayLen = 10000) {
  return {
    displayLen,
    hiddenRunCount: 0,
    expandedRunCount: 0,
    layoutRevision,
  };
}

function makeLineRow(index: number, prefix = 'line') {
  return {
    kind: 'line' as const,
    index,
    content: `${prefix}-${index}`,
    segments: [],
    visualIndex: index,
    hidden: false,
    fold: null,
    rowStyle: null,
  };
}

function makeResult(
  start: number,
  count: number,
  options: {
    prefix?: string;
    layoutRevision?: number;
    displayLen?: number;
    holes?: number[];
    nullRows?: boolean;
  } = {},
) {
  const {
    prefix = 'line',
    layoutRevision = 7,
    displayLen = 10000,
    holes = [],
    nullRows = false,
  } = options;
  const holeSet = new Set(holes);
  const rows = Array.from({ length: count }, (_, offset) =>
    nullRows || holeSet.has(offset) ? null : makeLineRow(start + offset, prefix),
  );
  return {
    rows,
    sessionId: 's1',
    revision: 1,
    layout: defaultLayout(layoutRevision, displayLen),
  };
}

interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

function baseProps(overrides: Record<string, unknown> = {}) {
  return {
    totalLines: 10000,
    visibleLineCount: 10000,
    rawLineCount: 10000,
    layoutRevision: 7,
    fileId: 'f1',
    searchQuery: '',
    searchConfig: SEARCH_CONFIG,
    ...overrides,
  };
}

interface RequestRecord {
  start: number;
  count: number;
}

function installImmediateMock() {
  const requests: RequestRecord[] = [];
  const deferQueue: Deferred<ReturnType<typeof makeResult>>[] = [];
  readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
    requests.push({ start, count });
    const pending = deferQueue.shift();
    if (pending) return pending.promise;
    return Promise.resolve(makeResult(start, count));
  });
  return { requests, deferQueue };
}

async function flushMicrotasks() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function scrollTo(viewer: HTMLElement, top: number) {
  await act(async () => {
    (viewer as HTMLDivElement).scrollTop = top;
    viewer.dispatchEvent(new Event('scroll'));
    await new Promise((resolve) => setTimeout(resolve, 60));
  });
}

afterEach(() => {
  cleanup();
  readDisplayRowsMock.mockReset();
  rowState.renders.clear();
  rowState.lineRefs.clear();
  rowState.content.clear();
  vi.useRealTimers();
  if (originalClientHeight) {
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight);
  }
  if (originalClientWidth) {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', originalClientWidth);
  }
});

describe('LogViewer 预取缺口调度', () => {
  it('首屏视口测量增长只补尾部缺口', async () => {
    mockViewportSize();
    const { requests } = installImmediateMock();
    render(<LogViewer {...baseProps()} />);
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    expect(requests.slice(0, 2)).toEqual([
      { start: 0, count: 401 },
      { start: 401, count: 29 },
    ]);
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(requests).toHaveLength(2);
  });

  it('空文件不发请求，小文件只请求一次完整区间', async () => {
    mockViewportSize();
    const { requests } = installImmediateMock();
    const first = render(
      <LogViewer {...baseProps({ totalLines: 0, visibleLineCount: 0, rawLineCount: 0 })} />,
    );
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(requests).toEqual([]);
    first.unmount();

    requests.length = 0;
    render(
      <LogViewer {...baseProps({ totalLines: 10, visibleLineCount: 10, rawLineCount: 10 })} />,
    );
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(1));
    expect(requests).toEqual([{ start: 0, count: 10 }]);
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(requests).toEqual([{ start: 0, count: 10 }]);
  });

  it('首屏挂起请求与视口测量缺口差集不重复请求', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const first = deferred<ReturnType<typeof makeResult>>();
    let requestIndex = 0;
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      requestIndex += 1;
      if (requestIndex === 1) return first.promise;
      return Promise.resolve(makeResult(start, count));
    });
    render(<LogViewer {...baseProps()} />);
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    expect(requests[0]).toEqual({ start: 0, count: 401 });
    expect(requests[1]).toEqual({ start: 401, count: 29 });
    await act(async () => {
      first.resolve(makeResult(0, 401));
      await new Promise((resolve) => setTimeout(resolve, 80));
    });
    expect(requests).toHaveLength(2);
  });

  it('主预取在途时对账不重复请求同一区间', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const pending = deferred<ReturnType<typeof makeResult>>();
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      return pending.promise;
    });
    render(
      <LogViewer {...baseProps({ totalLines: 100, visibleLineCount: 100, rawLineCount: 100 })} />,
    );
    await waitFor(() => expect(requests).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(requests).toEqual([{ start: 0, count: 100 }]);
    await act(async () => {
      pending.resolve(makeResult(0, 100, { displayLen: 100 }));
      await new Promise((resolve) => setTimeout(resolve, 80));
    });
    expect(requests).toEqual([{ start: 0, count: 100 }]);
  });

  it('窗口平移 50 行/25 行只请求缺失行且保持引用稳定、可见区外不重渲染', async () => {
    mockViewportSize();
    const { requests, deferQueue } = installImmediateMock();
    const { container } = render(<LogViewer {...baseProps()} />);
    const viewer = container.querySelector('[data-logviewer]') as HTMLElement;
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    await new Promise((resolve) => setTimeout(resolve, 80));

    // 跳至稳态窗口：windowStart=450，预取 [150,880)，已有 [0,430) 只需补 [430,880)
    await scrollTo(viewer, 10000);
    await waitFor(() => expect(requests).toContainEqual({ start: 430, count: 450 }));
    await new Promise((resolve) => setTimeout(resolve, 120));

    // 平移 50 行：windowStart 450 -> 500，预取 [200,930)，仅缺 [880,930)
    const move50 = deferred<ReturnType<typeof makeResult>>();
    deferQueue.push(move50);
    const before50 = requests.length;
    await scrollTo(viewer, 11000);
    await waitFor(() => expect(requests.length).toBe(before50 + 1));
    expect(requests[requests.length - 1]).toEqual({ start: 880, count: 50 });
    await new Promise((resolve) => setTimeout(resolve, 80));
    const visible50 = Array.from({ length: 130 }, (_, i) => 500 + i);
    const refsBefore50 = new Map<number, unknown>();
    for (const idx of visible50) refsBefore50.set(idx, rowState.lineRefs.get(idx));
    expect([...refsBefore50.values()].every((value) => value !== undefined)).toBe(true);
    rowState.renders.clear();
    await act(async () => {
      move50.resolve(makeResult(880, 50, { prefix: 'new' }));
      await new Promise((resolve) => setTimeout(resolve, 80));
    });
    const renderedVisible50 = visible50.reduce(
      (sum, idx) => sum + (rowState.renders.get(idx) ?? 0),
      0,
    );
    expect(renderedVisible50).toBe(0);
    for (const idx of visible50) {
      expect(rowState.lineRefs.get(idx)).toBe(refsBefore50.get(idx));
    }
    expect(requests).toHaveLength(before50 + 1);

    // 再平移 25 行：windowStart 500 -> 525，预取 [225,955)，仅缺 [930,955)
    const move25 = deferred<ReturnType<typeof makeResult>>();
    deferQueue.push(move25);
    const before25 = requests.length;
    await scrollTo(viewer, 11500);
    await waitFor(() => expect(requests.length).toBe(before25 + 1));
    expect(requests[requests.length - 1]).toEqual({ start: 930, count: 25 });
    await new Promise((resolve) => setTimeout(resolve, 80));
    const visible25 = Array.from({ length: 130 }, (_, i) => 525 + i);
    const refsBefore25 = new Map<number, unknown>();
    for (const idx of visible25) refsBefore25.set(idx, rowState.lineRefs.get(idx));
    expect([...refsBefore25.values()].every((value) => value !== undefined)).toBe(true);
    rowState.renders.clear();
    await act(async () => {
      move25.resolve(makeResult(930, 25, { prefix: 'new' }));
      await new Promise((resolve) => setTimeout(resolve, 80));
    });
    const renderedVisible25 = visible25.reduce(
      (sum, idx) => sum + (rowState.renders.get(idx) ?? 0),
      0,
    );
    expect(renderedVisible25).toBe(0);
    for (const idx of visible25) {
      expect(rowState.lineRefs.get(idx)).toBe(refsBefore25.get(idx));
    }
    expect(requests).toHaveLength(before25 + 1);
  });

  it('完全覆盖的窗口平移不发 RPC', async () => {
    mockViewportSize();
    const { requests } = installImmediateMock();
    const { container } = render(<LogViewer {...baseProps()} />);
    const viewer = container.querySelector('[data-logviewer]') as HTMLElement;
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    await new Promise((resolve) => setTimeout(resolve, 80));

    await scrollTo(viewer, 10000);
    await waitFor(() => expect(requests).toContainEqual({ start: 430, count: 450 }));
    await new Promise((resolve) => setTimeout(resolve, 100));
    requests.length = 0;
    rowState.renders.clear();

    // 回滚到 9000：windowStart 400，预取 [100,830) 完全落在已缓存 [0,880) 内
    await scrollTo(viewer, 9000);
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(requests).toEqual([]);
  });

  it('多缺口按连续段分别请求，部分响应与乱序返回后立即补拉剩余缺口', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const pendingByStart = new Map<number, Deferred<ReturnType<typeof makeResult>>>();
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      if (start === 0) {
        return Promise.resolve(makeResult(0, count, { holes: [1, 2, 5, 6], displayLen: 120 }));
      }
      const pending = deferred<ReturnType<typeof makeResult>>();
      pendingByStart.set(start, pending);
      return pending.promise;
    });
    render(
      <LogViewer {...baseProps({ totalLines: 120, visibleLineCount: 120, rawLineCount: 120 })} />,
    );
    await waitFor(() => expect(requests).toContainEqual({ start: 1, count: 2 }));
    await waitFor(() => expect(requests).toContainEqual({ start: 5, count: 2 }));
    expect(requests.some((req) => req.start === 1 && req.count === 6)).toBe(false);
    // 乱序：先返回后面的缺口 [5,7)
    await act(async () => {
      pendingByStart.get(5)!.resolve(makeResult(5, 2, { displayLen: 120 }));
      await Promise.resolve();
      await Promise.resolve();
    });
    // 前面的缺口 [1,3) 部分成功（只写入 key=1），剩余 [2,3) 应立即补拉
    await act(async () => {
      pendingByStart.get(1)!.resolve({
        ...makeResult(1, 2, { displayLen: 120 }),
        rows: [makeLineRow(1), null],
      });
      await Promise.resolve();
      await Promise.resolve();
    });
    await waitFor(() => expect(requests).toContainEqual({ start: 2, count: 1 }));
    await act(async () => {
      pendingByStart.get(2)!.resolve(makeResult(2, 1, { displayLen: 120 }));
      await Promise.resolve();
      await Promise.resolve();
    });
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(requests).toHaveLength(4);
    expect(requests.slice(1)).toEqual([
      { start: 1, count: 2 },
      { start: 5, count: 2 },
      { start: 2, count: 1 },
    ]);
  });

  it('全 null 响应不发布状态，仅由单个 200ms timer 重试', async () => {
    mockViewportSize();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const requests: RequestRecord[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      if (requests.length <= 2) {
        return Promise.resolve(makeResult(start, count, { nullRows: true, displayLen: 4 }));
      }
      return Promise.resolve(makeResult(start, count, { displayLen: 4, prefix: 'ok' }));
    });
    render(<LogViewer {...baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 })} />);
    await flushMicrotasks();
    expect(requests).toHaveLength(1);
    await act(async () => {
      vi.advanceTimersByTime(199);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(requests).toHaveLength(1);
    await act(async () => {
      vi.advanceTimersByTime(1);
      await Promise.resolve();
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(requests).toHaveLength(2);
    await act(async () => {
      vi.advanceTimersByTime(199);
      await Promise.resolve();
    });
    expect(requests).toHaveLength(2);
    await act(async () => {
      vi.advanceTimersByTime(1);
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(requests).toHaveLength(3);
    await act(async () => {
      vi.advanceTimersByTime(1000);
      await Promise.resolve();
    });
    expect(requests).toHaveLength(3);
  });

  it('部分进展立即补拉剩余缺口且不调度重试延迟', async () => {
    mockViewportSize();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const requests: RequestRecord[] = [];
    const first = deferred<ReturnType<typeof makeResult>>();
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      if (requests.length === 1) return first.promise;
      return Promise.resolve(makeResult(start, count, { displayLen: 2, prefix: 'ok' }));
    });
    render(<LogViewer {...baseProps({ totalLines: 2, visibleLineCount: 2, rawLineCount: 2 })} />);
    await flushMicrotasks();
    expect(requests).toEqual([{ start: 0, count: 2 }]);
    await act(async () => {
      first.resolve({
        ...makeResult(0, 2, { displayLen: 2 }),
        rows: [makeLineRow(0), null],
      });
      await Promise.resolve();
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(requests).toEqual([
      { start: 0, count: 2 },
      { start: 1, count: 1 },
    ]);
    await act(async () => {
      vi.advanceTimersByTime(1000);
      await Promise.resolve();
    });
    expect(requests).toHaveLength(2);
  });

  it('版本刷新保留旧行占位并在新响应到达后替换', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const deferreds: Deferred<ReturnType<typeof makeResult>>[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      const pending = deferred<ReturnType<typeof makeResult>>();
      deferreds.push(pending);
      return pending.promise;
    });
    const props = baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 });
    const { rerender } = render(<LogViewer {...props} updateTrigger={0} />);
    await waitFor(() => expect(requests).toHaveLength(1));
    await act(async () => {
      deferreds[0].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'old' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('old-0'));

    rerender(<LogViewer {...props} updateTrigger={1} />);
    await waitFor(() => expect(requests).toHaveLength(2));
    expect(requests[1]).toEqual(requests[0]);
    expect(rowState.content.get(0)).toBe('old-0');
    await act(async () => {
      deferreds[1].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'new' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('new-0'));
  });

  it('旧版本迟到响应被丢弃且不阻塞新版本相同区间请求', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const deferreds: Deferred<ReturnType<typeof makeResult>>[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      const pending = deferred<ReturnType<typeof makeResult>>();
      deferreds.push(pending);
      return pending.promise;
    });
    const props = baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 });
    const { rerender } = render(<LogViewer {...props} updateTrigger={0} />);
    await waitFor(() => expect(requests).toHaveLength(1));
    rerender(<LogViewer {...props} updateTrigger={1} />);
    await waitFor(() => expect(requests).toHaveLength(2));
    expect(requests[1]).toEqual(requests[0]);
    await act(async () => {
      deferreds[1].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'new' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('new-0'));
    await act(async () => {
      deferreds[0].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'old' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    expect(rowState.content.get(0)).toBe('new-0');
  });

  it('展开段数量变化清空旧行并重新拉取', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const deferreds: Deferred<ReturnType<typeof makeResult>>[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      const pending = deferred<ReturnType<typeof makeResult>>();
      deferreds.push(pending);
      return pending.promise;
    });
    const props = baseProps({
      totalLines: 4,
      visibleLineCount: 4,
      rawLineCount: 4,
      expandedRunCount: 0,
    });
    const { rerender } = render(<LogViewer {...props} layoutRevision={7} />);
    await waitFor(() => expect(requests).toHaveLength(1));
    await act(async () => {
      deferreds[0].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'old' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('old-0'));

    rerender(<LogViewer {...props} totalLines={5} layoutRevision={8} expandedRunCount={1} />);
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    expect(rowState.content.get(0)).not.toBe('old-0');
    await act(async () => {
      deferreds[1].resolve(
        makeResult(0, requests[1].count, {
          displayLen: 5,
          layoutRevision: 8,
          prefix: 'new',
        }),
      );
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('new-0'));
  });

  it('watch 重建清空旧行、显示轮转提示并重新拉取', async () => {
    mockViewportSize();
    const requests: RequestRecord[] = [];
    const deferreds: Deferred<ReturnType<typeof makeResult>>[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      const pending = deferred<ReturnType<typeof makeResult>>();
      deferreds.push(pending);
      return pending.promise;
    });
    const baseLayout = defaultLayout(7, 4);
    const watchBase = {
      fileId: 'f1',
      sessionId: 's1',
      revision: 1,
      sequence: 1,
      generation: 1,
      appendedTotal: 0,
      state: 'ready' as const,
      change: 'unchanged' as const,
      rawLineCount: 4,
      lineCount: 4,
      matchCount: 4,
      displayLayout: baseLayout,
      size: 20,
    };
    const props = baseProps({
      totalLines: 4,
      visibleLineCount: 4,
      rawLineCount: 4,
      watching: true,
      isActive: true,
    });
    const { rerender, container } = render(<LogViewer {...props} watchStatus={watchBase} />);
    await waitFor(() => expect(requests).toHaveLength(1));
    await act(async () => {
      deferreds[0].resolve(makeResult(0, 4, { displayLen: 4, prefix: 'old' }));
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('old-0'));

    rerender(
      <LogViewer
        {...props}
        watchStatus={{
          ...watchBase,
          revision: 2,
          sequence: 2,
          generation: 2,
          change: 'replace',
          size: 21,
        }}
      />,
    );
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(2));
    expect(rowState.content.get(0)).not.toBe('old-0');
    expect(container.textContent).toContain('文件已轮转');
    await act(async () => {
      deferreds[1].resolve(
        makeResult(requests[1].start, requests[1].count, {
          displayLen: 4,
          prefix: 'new',
        }),
      );
      await new Promise((resolve) => setTimeout(resolve, 50));
    });
    await waitFor(() => expect(rowState.content.get(0)).toBe('new-0'));
  });

  it('StrictMode 双 effect 首次加载仅一次请求', async () => {
    mockViewportSize();
    const { requests } = installImmediateMock();
    render(
      <React.StrictMode>
        <LogViewer {...baseProps({ totalLines: 100, visibleLineCount: 100, rawLineCount: 100 })} />
      </React.StrictMode>,
    );
    await waitFor(() => expect(requests.length).toBeGreaterThanOrEqual(1));
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(requests).toEqual([{ start: 0, count: 100 }]);
  });

  it('重试 timer 到期时缺口已被新版本响应补齐则不发起 RPC', async () => {
    mockViewportSize();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const requests: RequestRecord[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      if (requests.length === 1) {
        return Promise.resolve(makeResult(start, count, { displayLen: 4, nullRows: true }));
      }
      return Promise.resolve(makeResult(start, count, { displayLen: 4, prefix: 'ok' }));
    });
    const props = baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 });
    const { rerender } = render(<LogViewer {...props} updateTrigger={0} />);
    await flushMicrotasks();
    expect(requests).toHaveLength(1);
    rerender(<LogViewer {...props} updateTrigger={1} />);
    await flushMicrotasks();
    await flushMicrotasks();
    expect(requests).toHaveLength(2);
    await act(async () => {
      vi.advanceTimersByTime(200);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(requests).toHaveLength(2);
  });

  it('卸载清理 timer 且迟到响应无副作用', async () => {
    mockViewportSize();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const requests: RequestRecord[] = [];
    const pending = deferred<ReturnType<typeof makeResult>>();
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      return pending.promise;
    });
    const { unmount } = render(
      <LogViewer {...baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 })} />,
    );
    await flushMicrotasks();
    expect(requests).toHaveLength(1);
    unmount();
    await act(async () => {
      pending.resolve(makeResult(0, 4, { displayLen: 4 }));
      await Promise.resolve();
    });
    await act(async () => {
      vi.advanceTimersByTime(1000);
      await Promise.resolve();
    });
    expect(requests).toHaveLength(1);
  });

  it('卸载清除待触发的重试 timer，不再发起请求', async () => {
    mockViewportSize();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const requests: RequestRecord[] = [];
    readDisplayRowsMock.mockImplementation((_fileId: string, start: number, count: number) => {
      requests.push({ start, count });
      return Promise.resolve(makeResult(start, count, { displayLen: 4, nullRows: true }));
    });
    const { unmount } = render(
      <LogViewer {...baseProps({ totalLines: 4, visibleLineCount: 4, rawLineCount: 4 })} />,
    );
    await flushMicrotasks();
    expect(requests).toHaveLength(1);
    unmount();
    await act(async () => {
      vi.advanceTimersByTime(1000);
      await Promise.resolve();
    });
    expect(requests).toHaveLength(1);
  });
});
