import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { SearchResultsPanel } from './SearchResultsPanel';
import { getSearchResultsPage } from '../bridge_client';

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
  getSearchResultsPage: vi.fn(),
}));

const pageRows = Array.from({ length: 50 }, (_, i) => ({
  rank: i,
  visualIndex: i,
  content: `match ${i}`,
  hidden: false,
}));

describe('SearchResultsPanel 分页', () => {
  beforeEach(() => {
    vi.mocked(getSearchResultsPage).mockReset().mockResolvedValue(pageRows);
  });

  afterEach(cleanup);

  it('初始只请求第一页，不自动拉取全部分页', async () => {
    render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={0}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );

    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(1));
    expect(getSearchResultsPage).toHaveBeenCalledWith('f1', 0, 50);
    expect(screen.getByText('50 / 500')).toBeTruthy();
  });

  it('后端宽松正则搜索词在结果行内仍高亮匹配片段', async () => {
    vi.mocked(getSearchResultsPage).mockResolvedValue([
      { rank: 0, visualIndex: 2, content: 'xx error yy', hidden: false },
    ]);
    const { container } = render(
      <SearchResultsPanel
        fileId="f1"
        query="(?i)ERROR"
        matchCount={1}
        currentRank={-1}
        searchConfig={{ regex: true, caseSensitive: true, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy());
    const highlighted = Array.from(container.querySelectorAll('span.rounded-sm')).map(
      (el) => el.textContent,
    );
    expect(highlighted).toEqual(['error']);
  });

  it('点击结果传出匹配 rank', async () => {
    const onJump = vi.fn();
    render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={0}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={onJump}
      />,
    );

    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalled());
    fireEvent.click(screen.getByTitle(/^跳转到第 1 个匹配/));
    expect(onJump).toHaveBeenCalledWith(0);
  });

  it('批量页只调用一次，隐藏结果不可跳转', async () => {
    vi.mocked(getSearchResultsPage).mockResolvedValue([
      { rank: 0, visualIndex: 3, content: 'visible MATCH', hidden: false },
      { rank: 1, visualIndex: -1, content: 'hidden MATCH', hidden: true },
    ]);
    const onJump = vi.fn();
    render(
      <SearchResultsPanel
        fileId="f1"
        query="MATCH"
        matchCount={2}
        currentRank={-1}
        onJumpToRank={onJump}
      />,
    );

    await waitFor(() => expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy());
    expect(getSearchResultsPage).toHaveBeenCalledWith('f1', 0, 50);

    fireEvent.click(screen.getByTitle(/^跳转到第 1 个匹配/));
    expect(onJump).toHaveBeenCalledWith(0);

    const hidden = screen.getByTitle(/^该匹配被当前过滤层隐藏/) as HTMLButtonElement;
    expect(hidden.disabled).toBe(false);
    fireEvent.click(hidden);
    expect(onJump).toHaveBeenCalledTimes(2);
    expect(onJump).toHaveBeenLastCalledWith(1);
  });
  it('结果 tooltip 包含完整内容，隐藏结果标注原因', async () => {
    vi.mocked(getSearchResultsPage).mockResolvedValue([
      { rank: 0, visualIndex: 0, content: 'a very long match content', hidden: false },
      { rank: 1, visualIndex: -1, content: 'hidden match content', hidden: true },
    ]);
    render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={2}
        currentRank={-1}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy());
    expect(screen.getByTitle(/^跳转到第 1 个匹配/).getAttribute('title')).toContain(
      'a very long match content',
    );
    expect(screen.getByTitle(/^该匹配被当前过滤层隐藏/).getAttribute('title')).toContain(
      'hidden match content',
    );
  });
});

describe('SearchResultsPanel 条件变化重置', () => {
  afterEach(cleanup);

  it('同查询修改 regex 且 matchCount 收缩时重置并重载第一页', async () => {
    vi.mocked(getSearchResultsPage)
      .mockReset()
      .mockResolvedValueOnce(pageRows)
      .mockResolvedValueOnce([
        { rank: 0, visualIndex: 0, content: 'only new match', hidden: false },
      ]);

    const { rerender } = render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={-1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(1));
    expect(screen.getByText('50 / 500')).toBeTruthy();

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={1}
        currentRank={-1}
        searchConfig={{ regex: true, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );

    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(2));
    expect(getSearchResultsPage).toHaveBeenLastCalledWith('f1', 0, 50);
    expect(screen.getByText('1 / 1')).toBeTruthy();
    expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy();
    expect(screen.queryByTitle(/match 3$/)).toBeNull();
  });

  it('同配置 matchCount 收缩时重置并重载第一页', async () => {
    vi.mocked(getSearchResultsPage)
      .mockReset()
      .mockResolvedValueOnce(pageRows)
      .mockResolvedValueOnce(
        Array.from({ length: 5 }, (_, i) => ({
          rank: i,
          visualIndex: i,
          content: `shrunk ${i}`,
          hidden: false,
        })),
      );

    const { rerender } = render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={500}
        currentRank={-1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(1));

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={5}
        currentRank={-1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );

    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(2));
    expect(getSearchResultsPage).toHaveBeenLastCalledWith('f1', 0, 50);
    expect(screen.getByText('5 / 5')).toBeTruthy();
    expect(screen.getByTitle(/^跳转到第 1 个匹配/).getAttribute('title')).toContain('shrunk 0');
  });

  it('matchCount 增加时保留已加载页不重置', async () => {
    vi.mocked(getSearchResultsPage).mockReset().mockResolvedValue(pageRows);
    const { rerender } = render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={100}
        currentRank={-1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(1));

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={200}
        currentRank={-1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await Promise.resolve();
    expect(getSearchResultsPage).toHaveBeenCalledTimes(1);
    expect(screen.getByText('50 / 200')).toBeTruthy();
  });
});

describe('SearchResultsPanel 管线刷新', () => {
  afterEach(cleanup);

  it('pipelineRevision 变化时重载结果并刷新隐藏状态', async () => {
    vi.mocked(getSearchResultsPage)
      .mockReset()
      .mockResolvedValueOnce([{ rank: 0, visualIndex: 0, content: 'MATCH', hidden: false }])
      .mockResolvedValueOnce([{ rank: 0, visualIndex: -1, content: 'MATCH', hidden: true }]);

    const onJump = vi.fn();
    const { rerender } = render(
      <SearchResultsPanel
        fileId="f1"
        query="MATCH"
        matchCount={1}
        currentRank={-1}
        pipelineRevision={0}
        onJumpToRank={onJump}
      />,
    );
    await waitFor(() => expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy());

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="MATCH"
        matchCount={1}
        currentRank={-1}
        pipelineRevision={1}
        onJumpToRank={onJump}
      />,
    );

    await waitFor(() => expect(screen.getByTitle(/^该匹配被当前过滤层隐藏/)).toBeTruthy());
    expect(getSearchResultsPage).toHaveBeenCalledTimes(2);
    const hidden = screen.getByTitle(/^该匹配被当前过滤层隐藏/) as HTMLButtonElement;
    expect(hidden.disabled).toBe(false);
    expect(hidden.title).toContain('展开所在隐藏段');
  });

  it('layoutRevision 变化时重载结果；includeHidden 配置变化也触发重载', async () => {
    vi.mocked(getSearchResultsPage)
      .mockReset()
      .mockResolvedValueOnce([{ rank: 0, visualIndex: 0, content: 'first', hidden: false }])
      .mockResolvedValueOnce([{ rank: 0, visualIndex: 0, content: 'expanded match', hidden: true }])
      .mockResolvedValueOnce([{ rank: 0, visualIndex: -1, content: 'hidden match', hidden: true }]);
    const { rerender } = render(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={1}
        currentRank={-1}
        pipelineRevision={0}
        layoutRevision={0}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(screen.getByTitle(/^跳转到第 1 个匹配/)).toBeTruthy());

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={1}
        currentRank={-1}
        pipelineRevision={0}
        layoutRevision={1}
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(2));
    expect(screen.getByTitle(/expanded match/)).toBeTruthy();

    rerender(
      <SearchResultsPanel
        fileId="f1"
        query="match"
        matchCount={1}
        currentRank={-1}
        pipelineRevision={0}
        layoutRevision={1}
        searchConfig={{
          regex: false,
          caseSensitive: false,
          wholeWord: false,
          includeHidden: true,
        }}
        onJumpToRank={vi.fn()}
      />,
    );
    await waitFor(() => expect(getSearchResultsPage).toHaveBeenCalledTimes(3));
    expect(screen.getByTitle(/^该匹配被当前过滤层隐藏/)).toBeTruthy();
  });
});
