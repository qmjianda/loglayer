import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { FileTree } from './FileTree';
import { listDirectory } from '../bridge_client';

afterEach(cleanup);

const copyTextWithFeedback = vi.fn();

vi.mock('../bridge_client', () => ({
  listDirectory: vi.fn(),
}));

vi.mock('../utils/clipboard', () => ({
  copyTextWithFeedback: (...args: unknown[]) => copyTextWithFeedback(...args),
}));

const file = { name: 'app.log', path: '/tmp/ws/app.log', isDir: false, size: 12 };
const openedFile = {
  id: 'f1',
  name: 'app.log',
  path: '/tmp/ws/app.log',
  wasOpen: true,
};

function renderTree(overrides: Record<string, unknown> = {}) {
  const onFileClick = vi.fn();
  const onFileRemove = vi.fn();
  const onFileRemoveFromHistory = vi.fn();
  render(
    <FileTree
      rootPath="/tmp/ws"
      rootName="ws"
      onFileClick={onFileClick}
      openedFiles={[openedFile]}
      onFileRemove={onFileRemove}
      onFileRemoveFromHistory={onFileRemoveFromHistory}
      {...overrides}
    />,
  );
  return { onFileClick, onFileRemove, onFileRemoveFromHistory };
}

describe('FileTree 交互', () => {
  beforeEach(() => {
    vi.mocked(listDirectory)
      .mockReset()
      .mockResolvedValue([file] as any);
    copyTextWithFeedback.mockClear();
  });

  it('键盘 Enter 打开文件，行具备 tree 语义', async () => {
    const { onFileClick } = renderTree();
    const row = await screen.findByRole('treeitem', { name: /app\.log/ });

    expect(row.getAttribute('aria-level')).toBe('2');
    fireEvent.keyDown(row, { key: 'Enter' });
    expect(onFileClick).toHaveBeenCalledWith('/tmp/ws/app.log', 'app.log');
  });

  it('右键菜单复制路径并关闭已打开文件', async () => {
    const { onFileRemove } = renderTree();
    const name = await screen.findByText('app.log');
    fireEvent.contextMenu(name);

    fireEvent.click(await screen.findByText('复制路径'));
    expect(copyTextWithFeedback).toHaveBeenCalledWith(
      '/tmp/ws/app.log',
      '已复制文件路径',
      '/tmp/ws/app.log',
    );

    fireEvent.contextMenu(name);
    fireEvent.click(await screen.findByText('关闭文件'));
    expect(onFileRemove).toHaveBeenCalledWith('f1');
  });

  it('Unix 大小写不同的同名文件只标记精确匹配项激活/已打开', async () => {
    vi.mocked(listDirectory).mockResolvedValue([
      { name: 'App.log', path: '/tmp/ws/App.log', isDir: false, size: 1 },
      { name: 'app.log', path: '/tmp/ws/app.log', isDir: false, size: 2 },
    ] as any);
    renderTree({
      activeFilePath: '/tmp/ws/App.log',
      openedFiles: [{ id: 'upper', path: '/tmp/ws/App.log', wasOpen: true }],
    });
    const upper = await screen.findByTestId('file-tree-item-/tmp/ws/App.log');
    const lower = await screen.findByTestId('file-tree-item-/tmp/ws/app.log');
    expect(upper.getAttribute('aria-selected')).toBe('true');
    expect(lower.getAttribute('aria-selected')).toBe('false');
    expect(screen.getAllByTitle('已打开')).toHaveLength(1);
  });

  it('未打开文件时关闭操作禁用', async () => {
    renderTree({ openedFiles: [] });
    const name = await screen.findByText('app.log');

    fireEvent.contextMenu(name);
    const closeItem = (await screen.findByText('关闭文件')).closest('[role="menuitem"]');
    expect(closeItem?.getAttribute('data-disabled')).not.toBeNull();
  });

  it('历史文件菜单提供从历史移除', async () => {
    const { onFileRemoveFromHistory } = renderTree({
      openedFiles: [{ ...openedFile, wasOpen: false }],
    });
    const name = await screen.findByText('app.log');

    fireEvent.contextMenu(name);
    fireEvent.click(await screen.findByText('从历史中移除'));
    expect(onFileRemoveFromHistory).toHaveBeenCalledWith('f1');
  });

  it('刷新目录期间忽略较早请求的迟到响应，避免旧目录覆盖新内容', async () => {
    type Item = { name: string; path: string; isDir: boolean; size: number };
    let resolveFirst: (items: Item[]) => void = () => undefined;
    let resolveSecond: (items: Item[]) => void = () => undefined;
    const first = new Promise<Item[]>((resolve) => {
      resolveFirst = resolve;
    });
    const second = new Promise<Item[]>((resolve) => {
      resolveSecond = resolve;
    });
    vi.mocked(listDirectory)
      .mockImplementationOnce(() => first as never)
      .mockImplementationOnce(() => second as never);

    render(<FileTree rootPath="/tmp/ws" rootName="ws" onFileClick={vi.fn()} openedFiles={[]} />);
    const rootName = await screen.findByText('ws');
    fireEvent.contextMenu(rootName);
    fireEvent.click(await screen.findByText('刷新'));
    await waitFor(() => expect(listDirectory).toHaveBeenCalledTimes(2));

    await act(async () => {
      resolveSecond([{ name: 'new.log', path: '/tmp/ws/new.log', isDir: false, size: 1 }]);
    });
    expect(await screen.findByText('new.log')).toBeTruthy();

    await act(async () => {
      resolveFirst([{ name: 'stale.log', path: '/tmp/ws/stale.log', isDir: false, size: 1 }]);
    });
    expect(screen.queryByText('stale.log')).toBeNull();
    expect(screen.getByText('new.log')).toBeTruthy();
  });

  it('空目录显示中文空态', async () => {
    vi.mocked(listDirectory).mockResolvedValue([] as any);
    render(
      <FileTree rootPath="/tmp/empty" rootName="empty" onFileClick={vi.fn()} openedFiles={[]} />,
    );
    await waitFor(() => expect(screen.getByText('空文件夹')).toBeTruthy());
  });

  it('ArrowRight/ArrowLeft 展开与折叠文件夹', async () => {
    const folder = { name: 'logs', path: '/tmp/ws/logs', isDir: true, size: 0 };
    vi.mocked(listDirectory).mockImplementation(async (path: string) => {
      if (path === '/tmp/ws') return [folder] as any;
      if (path === '/tmp/ws/logs') return [file] as any;
      return [];
    });
    render(<FileTree rootPath="/tmp/ws" rootName="ws" onFileClick={vi.fn()} openedFiles={[]} />);

    const folderRow = (await screen.findByText('logs')).closest('[role="treeitem"]')!;
    expect(folderRow.getAttribute('aria-expanded')).toBe('false');
    fireEvent.keyDown(folderRow, { key: 'ArrowRight' });
    expect(await screen.findByText('app.log')).toBeTruthy();
    expect(folderRow.getAttribute('aria-expanded')).toBe('true');

    fireEvent.keyDown(folderRow, { key: 'ArrowLeft' });
    expect(folderRow.getAttribute('aria-expanded')).toBe('false');
  });
});
