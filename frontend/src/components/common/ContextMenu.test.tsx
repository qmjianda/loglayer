import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { ContextMenu } from './ContextMenu';

afterEach(cleanup);

describe('ContextMenu 中文菜单文案', () => {
  it('右键展开显示中文操作项', async () => {
    render(
      <ContextMenu
        trigger={<button type="button">触发菜单</button>}
        selectedText="ERROR"
        lineIndex={0}
        isBookmarked={false}
        onCopy={vi.fn()}
        onAddHighlight={vi.fn()}
        onAddFilter={vi.fn()}
        onToggleBookmark={vi.fn()}
      />,
    );
    fireEvent.contextMenu(screen.getByRole('button', { name: '触发菜单' }));
    expect(await screen.findByText('复制')).toBeTruthy();
    expect(screen.getByText('添加高亮')).toBeTruthy();
    expect(screen.getByText('添加过滤')).toBeTruthy();
    expect(screen.getByText('添加书签')).toBeTruthy();
  });

  it('已加书签时显示移除书签', async () => {
    render(
      <ContextMenu
        trigger={<button type="button">触发菜单</button>}
        lineIndex={0}
        isBookmarked
        onToggleBookmark={vi.fn()}
      />,
    );
    fireEvent.contextMenu(screen.getByRole('button', { name: '触发菜单' }));
    expect(await screen.findByText('移除书签')).toBeTruthy();
    expect(screen.queryByText('Add Bookmark')).toBeNull();
  });
});
