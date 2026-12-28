import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { InspectorBookmarks } from './InspectorBookmarks';

afterEach(cleanup);

describe('InspectorBookmarks 键盘可访问性', () => {
  const baseProps = {
    bookmarks: { 5: '检查超时' },
    previews: { 5: 'ERROR timeout' },
    onToggleBookmark: vi.fn(),
    onClearBookmarks: vi.fn(),
    onJumpToBookmark: vi.fn(),
  };

  it('书签条目支持 Enter/Space 跳转且具备按钮语义', () => {
    const onJumpToBookmark = vi.fn();
    render(<InspectorBookmarks {...baseProps} onJumpToBookmark={onJumpToBookmark} />);

    const item = screen.getByRole('button', { name: /#6/ });
    expect(item.tabIndex).toBe(0);
    fireEvent.keyDown(item, { key: 'Enter' });
    fireEvent.keyDown(item, { key: ' ' });
    expect(onJumpToBookmark).toHaveBeenCalledTimes(2);
    expect(onJumpToBookmark).toHaveBeenCalledWith(5);
  });

  it('删除书签按钮具备类型和名称，且不触发跳转', () => {
    const onJumpToBookmark = vi.fn();
    const onToggleBookmark = vi.fn();
    render(
      <InspectorBookmarks
        {...baseProps}
        onJumpToBookmark={onJumpToBookmark}
        onToggleBookmark={onToggleBookmark}
      />,
    );

    const remove = screen.getByRole('button', { name: '删除书签' });
    expect(remove.getAttribute('type')).toBe('button');
    expect(remove.className).toContain('focus-visible:opacity-100');
    fireEvent.keyDown(remove, { key: 'Enter' });
    fireEvent.click(remove);
    expect(onToggleBookmark).toHaveBeenCalledWith(5);
    expect(onJumpToBookmark).not.toHaveBeenCalled();
  });

  it('悬空锚点书签展示悬空提示并保留跳转/注释', () => {
    const onJumpToBookmark = vi.fn();
    render(
      <InspectorBookmarks
        {...baseProps}
        danglingBookmarks={{ 5: true }}
        onJumpToBookmark={onJumpToBookmark}
      />,
    );

    expect(screen.getByText('悬空')).toBeTruthy();
    expect(screen.getByText('检查超时')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /#6/ }));
    expect(onJumpToBookmark).toHaveBeenCalledWith(5);
  });
});
