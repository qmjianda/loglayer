import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readProcessedLines: vi.fn(),
}));

import { readProcessedLines } from '../bridge_client';

const mockReadProcessedLines = vi.mocked(readProcessedLines);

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

    const staleRequest = deferred<string[]>();
    const freshRequest = deferred<string[]>();
    mockReadProcessedLines
      .mockReturnValueOnce(staleRequest.promise)
      .mockReturnValueOnce(freshRequest.promise)
      .mockResolvedValue([]);

    const baseProps = {
      totalLines: 100,
      fileId: 'file-stale-fetch',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
      onAddLayer: vi.fn(),
    };

    const { rerender } = render(<LogViewer {...baseProps} updateTrigger={0} />);

    await waitFor(() => expect(mockReadProcessedLines).toHaveBeenCalledTimes(1));

    // 模拟过滤完成：管线数据版本递增，触发新的行拉取。
    rerender(<LogViewer {...baseProps} updateTrigger={1} />);
    await waitFor(() => expect(mockReadProcessedLines).toHaveBeenCalledTimes(2));

    freshRequest.resolve(Array.from({ length: 100 }, (_, index) => `fresh-line-${index}`));
    await screen.findByText('fresh-line-0');

    // 过滤前的请求此时才返回，必须被丢弃。
    staleRequest.resolve(Array.from({ length: 100 }, (_, index) => `stale-line-${index}`));
    await new Promise((resolve) => setTimeout(resolve, 50));

    expect(screen.getByText('fresh-line-0')).toBeTruthy();
    expect(screen.queryByText('stale-line-0')).toBeNull();
  });
});
