import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(),
}));

import { readDisplayRows } from '../bridge_client';
import type { DisplayRow } from '../generated/rpc';

const mockReadDisplayRows = vi.mocked(readDisplayRows);

function displayResult(prefix: string, layoutRevision = 0) {
  const rows: DisplayRow[] = Array.from({ length: 100 }, (_, index) => ({
    kind: 'line' as const,
    index,
    content: `${prefix}-line-${index}`,
    segments: [],
    visualIndex: index,
    hidden: false,
  }));
  return {
    rows,
    sessionId: 's1',
    revision: 2,
    layout: {
      displayLen: 100,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision,
    },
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

function restoreViewportSize() {
  if (originalClientHeight) {
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight);
  }
  if (originalClientWidth) {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', originalClientWidth);
  }
}

afterEach(() => {
  cleanup();
  restoreViewportSize();
  vi.clearAllMocks();
});

describe('LogViewer 过期行拉取响应', () => {
  it('过滤前的旧响应晚于新响应返回时不得覆盖新数据', async () => {
    mockViewportSize();

    const staleRequest = deferred<ReturnType<typeof displayResult>>();
    const freshRequest = deferred<ReturnType<typeof displayResult>>();
    mockReadDisplayRows
      .mockReturnValueOnce(staleRequest.promise)
      .mockReturnValueOnce(freshRequest.promise)
      .mockImplementation(async (_fileId, start, count) => ({
        rows: Array.from({ length: count }, (_, i) => ({
          kind: 'line' as const,
          index: start + i,
          content: `fallback-${start + i}`,
          segments: [],
          visualIndex: start + i,
          hidden: false,
        })),
        sessionId: 's1',
        revision: 2,
        layout: { displayLen: 100, hiddenRunCount: 0, expandedRunCount: 0, layoutRevision: 0 },
      }));

    const baseProps = {
      totalLines: 100,
      fileId: 'file-stale-fetch',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
      onAddLayer: vi.fn(),
    };

    const { rerender } = render(<LogViewer {...baseProps} updateTrigger={0} />);

    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalledTimes(1));

    // 模拟过滤完成：管线数据版本递增，触发新的行拉取。
    rerender(<LogViewer {...baseProps} updateTrigger={1} />);
    await waitFor(() => expect(mockReadDisplayRows).toHaveBeenCalledTimes(2));

    freshRequest.resolve(displayResult('fresh'));
    await screen.findByText('fresh-line-0');

    // 过滤前的请求此时才返回，必须被丢弃。
    staleRequest.resolve(displayResult('stale'));
    await new Promise((resolve) => setTimeout(resolve, 50));

    expect(screen.getByText('fresh-line-0')).toBeTruthy();
    expect(screen.queryByText('stale-line-0')).toBeNull();
  });
});
