import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render } from '@testing-library/react';

const { mockUpdateCacheStats } = vi.hoisted(() => ({
  mockUpdateCacheStats: vi.fn(),
}));

vi.mock('../hooks/useVirtualScroll', () => ({
  useVirtualScroll: () => ({
    metrics: {
      fps: 60,
      memoryMB: 0,
      cacheUsed: 0,
      cacheTotal: 5000,
      isLowFps: false,
      isHighMemory: false,
    },
    updateCacheStats: mockUpdateCacheStats,
  }),
}));

vi.mock('../bridge_client', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../bridge_client')>();
  return { ...actual, readProcessedLines: vi.fn(async () => []) };
});

import { LogViewer } from './LogViewer';

afterEach(() => {
  cleanup();
  mockUpdateCacheStats.mockClear();
});

const baseProps = {
  totalLines: 10,
  fileId: 'f1',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  onAddLayer: vi.fn(),
};

describe('LogViewer 调试性能指标缓存统计', () => {
  it('调试模式开启时向性能指示器同步当前已缓存行数', () => {
    render(<LogViewer {...baseProps} settings={{ debugMode: true } as any} />);
    expect(mockUpdateCacheStats).toHaveBeenCalledWith(0);
  });

  it('调试模式关闭时不更新缓存统计', () => {
    render(<LogViewer {...baseProps} settings={{ debugMode: false } as any} />);
    expect(mockUpdateCacheStats).not.toHaveBeenCalled();
  });
});
