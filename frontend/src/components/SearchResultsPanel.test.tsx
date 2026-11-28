import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { SearchResultsPanel } from './SearchResultsPanel';
import { getSearchMatchesRange, physicalToVisualIndex, readProcessedLines } from '../bridge_client';

vi.mock('react-virtuoso', () => ({
  Virtuoso: ({ data, itemContent }: any) => (
    <div data-testid="virtuoso">
      {data.map((row: any, index: number) => (
        <div key={index}>{itemContent(index, row)}</div>
      ))}
    </div>
  ),
}));

vi.mock('../bridge_client', () => ({
  getSearchMatchesRange: vi.fn(),
  physicalToVisualIndex: vi.fn(),
  readProcessedLines: vi.fn(),
}));

const physical = Array.from({ length: 50 }, (_, i) => i + 1);

describe('SearchResultsPanel 分页', () => {
  beforeEach(() => {
    vi.mocked(getSearchMatchesRange).mockReset().mockResolvedValue(physical);
    vi.mocked(physicalToVisualIndex)
      .mockReset()
      .mockImplementation(async (_fileId, index) => index);
    vi.mocked(readProcessedLines)
      .mockReset()
      .mockResolvedValue(physical.map((_, i) => ({ content: `match ${i}` })) as any);
  });

  it('初始只请求第一页，不自动拉取全部分页', async () => {
    render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={0}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToLine={vi.fn()}
      />,
    );

    await waitFor(() => expect(getSearchMatchesRange).toHaveBeenCalledTimes(1));
    expect(getSearchMatchesRange).toHaveBeenCalledWith('f1', 0, 50);
    expect(screen.getByText('50 / 500')).toBeTruthy();
  });

  it('点击结果跳转到对应 rank', async () => {
    const onJump = vi.fn();
    render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={0}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToLine={onJump}
      />,
    );

    await waitFor(() => expect(getSearchMatchesRange).toHaveBeenCalled());
    fireEvent.click(screen.getByTitle('跳转到第 1 个匹配'));
    expect(onJump).toHaveBeenCalledWith(0);
  });
});
