import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { ComponentProps } from 'react';
import { UnifiedPanel } from './UnifiedPanel';
import type { FileData } from '../hooks/useFileManagement';

afterEach(cleanup);

const historyFile: FileData = {
  id: 'hist-1',
  name: 'old.log',
  size: 10,
  lineCount: 1,
  rawCount: 1,
  layers: [],
  isBridged: true,
  path: '/tmp/old.log',
  wasOpen: false,
  history: { past: [], future: [] },
};

function renderPanel(overrides: Partial<ComponentProps<typeof UnifiedPanel>> = {}) {
  const props: ComponentProps<typeof UnifiedPanel> = {
    workspaceRoot: null,
    onOpenFileByPath: vi.fn(),
    files: [historyFile],
    activeFileId: null,
    onOpen: vi.fn(),
    onFileActivate: vi.fn(),
    onFileRemove: vi.fn(),
    onFileRemoveFromHistory: vi.fn(),
    recentFiles: [{ path: '/tmp/recent.log', name: 'recent.log', lastOpened: 1 }],
    onOpenRecent: vi.fn(),
    onRemoveRecent: vi.fn(),
    onClearRecent: vi.fn(),
    ...overrides,
  };
  return { ...render(<UnifiedPanel {...props} />), props };
}

describe('UnifiedPanel 键盘可访问性', () => {
  it('区块标题具备按钮语义、aria-expanded 并支持 Enter/Space 折叠', () => {
    renderPanel();

    const explorer = screen.getByRole('button', { name: /资源管理器/ });
    expect(explorer.getAttribute('aria-expanded')).toBe('true');
    expect(explorer.tabIndex).toBe(0);
    fireEvent.keyDown(explorer, { key: 'Enter' });
    expect(explorer.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText(/未选择项目文件夹/)).toBeNull();
    fireEvent.keyDown(explorer, { key: ' ' });
    expect(explorer.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText(/未选择项目文件夹/)).toBeTruthy();

    const recent = screen.getByRole('button', { name: /^最近文件/ });
    expect(recent.getAttribute('aria-expanded')).toBe('true');
    fireEvent.keyDown(recent, { key: 'Enter' });
    expect(recent.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByTestId('recent-file')).toBeNull();

    const history = screen.getByRole('button', { name: /^历史文件/ });
    fireEvent.keyDown(history, { key: ' ' });
    expect(history.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('old.log')).toBeNull();
  });

  it('最近文件行支持键盘打开，嵌套移除按钮不触发打开', () => {
    const { props } = renderPanel();

    const row = screen.getByRole('button', { name: /recent\.log/ });
    expect(row.tabIndex).toBe(0);
    fireEvent.keyDown(row, { key: 'Enter' });
    expect(props.onOpenRecent).toHaveBeenCalledWith('/tmp/recent.log', 'recent.log');
    fireEvent.keyDown(row, { key: ' ' });
    expect(props.onOpenRecent).toHaveBeenCalledTimes(2);

    const remove = screen.getByRole('button', { name: '从最近文件中移除' });
    expect(remove.getAttribute('type')).toBe('button');
    fireEvent.click(remove);
    expect(props.onRemoveRecent).toHaveBeenCalledWith('/tmp/recent.log');
    expect(props.onOpenRecent).toHaveBeenCalledTimes(2);
  });

  it('历史文件行支持键盘重新打开，删除按钮不触发打开且具备类型/名称', () => {
    const { props } = renderPanel();

    const row = screen.getByRole('button', { name: /old\.log/ });
    expect(row.tabIndex).toBe(0);
    expect(row.getAttribute('title')).toBe('点击重新打开');
    fireEvent.keyDown(row, { key: 'Enter' });
    expect(props.onFileActivate).toHaveBeenCalledWith('hist-1');
    fireEvent.keyDown(row, { key: ' ' });
    expect(props.onFileActivate).toHaveBeenCalledTimes(2);

    const remove = screen.getByRole('button', { name: '从历史中删除' });
    expect(remove.getAttribute('type')).toBe('button');
    fireEvent.click(remove);
    expect(props.onFileRemoveFromHistory).toHaveBeenCalledWith('hist-1');
    expect(props.onFileActivate).toHaveBeenCalledTimes(2);
  });

  it('浏览并打开按钮移除英文残留且声明按钮类型', () => {
    renderPanel();
    const open = screen.getByRole('button', { name: '浏览并打开' });
    expect(open.getAttribute('type')).toBe('button');
    expect(open.textContent).toBe('浏览并打开');
  });
});
