import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, cleanup, screen, fireEvent, waitFor } from '@testing-library/react';
import { SidebarView } from './SidebarView';

vi.mock('../../bridge_client', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../bridge_client')>();
  return { ...actual, getSearchResultsPage: vi.fn() };
});

vi.mock('react-virtuoso', () => ({
  Virtuoso: ({ data, itemContent }: any) => (
    <div data-testid="virtuoso">
      {data.map((row: any, index: number) => (
        <div key={index}>{itemContent(index, row)}</div>
      ))}
    </div>
  ),
}));

import { getSearchResultsPage } from '../../bridge_client';

const mockedGetSearchResultsPage = getSearchResultsPage as ReturnType<typeof vi.fn>;

afterEach(() => {
  cleanup();
  mockedGetSearchResultsPage.mockReset();
});

const baseProps = {
  activeView: 'search' as const,
  panelView: 'search' as const,
  setActiveView: vi.fn(),
  sidebarWidth: 288,
  setSidebarWidth: vi.fn(),
  isMobile: false,
  workspaceRoot: null,
  files: [],
  activeFileId: 'f1',
  activeFile: undefined,
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  setSearchConfig: vi.fn(),
  searchQuery: 'MATCH',
  setSearchQuery: vi.fn(),
  searchMatchCount: 1,
  currentMatchNumber: 1,
  isWatching: false,
  hasNewContent: false,
  onToggleWatch: vi.fn(),
  onOpenSettings: vi.fn(),
  onOpenFileByPath: vi.fn(),
  onOpen: vi.fn(),
  onFileActivate: vi.fn(),
  onFileRemove: vi.fn(),
  onFileRemoveFromHistory: vi.fn(),
  onFindNavigate: vi.fn(),
  onJumpToLine: vi.fn(),
  onJumpToRank: vi.fn(async () => -1),
  onWorkspaceResult: vi.fn(),
  recentFiles: [],
  onOpenRecent: vi.fn(),
  onRemoveRecent: vi.fn(),
  onClearRecent: vi.fn(),
};

describe('SidebarView 搜索结果点击坐标换算', () => {
  it('点击结果先按 rank 解析为可视索引，再触发可视索引跳转', async () => {
    mockedGetSearchResultsPage.mockResolvedValue([
      { rank: 0, visualIndex: 2, content: 'MATCH row', hidden: false },
    ]);
    const onJumpToRank = vi.fn(async () => 2);
    const onJumpToLine = vi.fn();
    render(<SidebarView {...baseProps} onJumpToRank={onJumpToRank} onJumpToLine={onJumpToLine} />);
    const result = await screen.findByTitle(/^跳转到第 1 个匹配/);
    fireEvent.click(result);
    await waitFor(() => expect(onJumpToRank).toHaveBeenCalledWith(0));
    await waitFor(() => expect(onJumpToLine).toHaveBeenCalledWith(2));
  });

  it('rank 解析失败（-1）时不触发跳转', async () => {
    mockedGetSearchResultsPage.mockResolvedValue([
      { rank: 0, visualIndex: -1, content: 'MATCH row', hidden: false },
    ]);
    const onJumpToRank = vi.fn(async () => -1);
    const onJumpToLine = vi.fn();
    render(<SidebarView {...baseProps} onJumpToRank={onJumpToRank} onJumpToLine={onJumpToLine} />);
    const result = await screen.findByTitle(/^跳转到第 1 个匹配/);
    fireEvent.click(result);
    await waitFor(() => expect(onJumpToRank).toHaveBeenCalledWith(0));
    expect(onJumpToLine).not.toHaveBeenCalled();
  });
});
