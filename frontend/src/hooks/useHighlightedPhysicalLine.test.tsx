import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../bridge_client', () => ({
  visualToPhysicalIndex: vi.fn(),
}));

import { visualToPhysicalIndex } from '../bridge_client';
import { useHighlightedPhysicalLine } from './useHighlightedPhysicalLine';

const visualToPhysicalMock = visualToPhysicalIndex as ReturnType<typeof vi.fn>;

beforeEach(() => {
  vi.clearAllMocks();
});

describe('useHighlightedPhysicalLine', () => {
  it('将可视高亮索引解析为物理行号，并在视图变化时刷新', async () => {
    visualToPhysicalMock.mockResolvedValueOnce(42).mockResolvedValueOnce(7);
    const { result, rerender } = renderHook(
      ({ activeFileId, highlightedIndex, revision }) =>
        useHighlightedPhysicalLine(activeFileId, highlightedIndex, revision),
      { initialProps: { activeFileId: 'f', highlightedIndex: 2, revision: 0 } },
    );
    await waitFor(() => expect(result.current).toBe(42));
    rerender({ activeFileId: 'f', highlightedIndex: 2, revision: 1 });
    await waitFor(() => expect(result.current).toBe(7));
    expect(visualToPhysicalMock).toHaveBeenLastCalledWith('f', 2);
  });

  it('无高亮或无效映射返回 null，且忽略过期异步结果', async () => {
    let resolveFirst!: (value: number) => void;
    const first = new Promise<number>((resolve) => {
      resolveFirst = resolve;
    });
    visualToPhysicalMock.mockReturnValueOnce(first).mockResolvedValueOnce(9);
    const { result, rerender } = renderHook(
      ({ activeFileId, highlightedIndex }) =>
        useHighlightedPhysicalLine(activeFileId, highlightedIndex, 0),
      { initialProps: { activeFileId: 'f', highlightedIndex: 0 } },
    );
    rerender({ activeFileId: 'g', highlightedIndex: 1 });
    await waitFor(() => expect(result.current).toBe(9));
    await act(async () => {
      resolveFirst(123);
    });
    expect(result.current).toBe(9);

    rerender({ activeFileId: 'g', highlightedIndex: null });
    expect(result.current).toBeNull();

    visualToPhysicalMock.mockResolvedValueOnce(-1);
    rerender({ activeFileId: 'g', highlightedIndex: 5 });
    await waitFor(() => expect(result.current).toBeNull());
  });
});
