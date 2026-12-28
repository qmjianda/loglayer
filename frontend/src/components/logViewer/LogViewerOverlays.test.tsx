import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { LayerType } from '../../types';
import { LogViewerOverlays } from './LogViewerOverlays';
import { copyTextWithFeedback } from '../../utils/clipboard';

vi.mock('../../utils/clipboard', () => ({ copyTextWithFeedback: vi.fn() }));

function props(overrides: Record<string, unknown> = {}) {
  return {
    contextMenu: {
      x: 10,
      y: 20,
      text: 'ERROR boom',
      lineContent: 'ERROR boom',
      lineIndex: 0,
    },
    contextMenuPosition: null,
    contextMenuRef: { current: null },
    onContextMenuKeyDown: vi.fn(),
    onCloseContextMenu: vi.fn(),
    onExpandJson: vi.fn(),
    onAddLayer: vi.fn(),
    onToggleBookmark: vi.fn(),
    onUpdateBookmarkComment: vi.fn(),
    displayRows: new Map([
      [
        0,
        {
          kind: 'line' as const,
          index: 5,
          content: 'ERROR boom',
          segments: [],
          hidden: false,
        },
      ],
    ]),
    commentPopover: null,
    onCloseComment: vi.fn(),
    expandedJsonLine: null,
    onCloseJson: vi.fn(),
    ...overrides,
  };
}

describe('LogViewerOverlays 浮层', () => {
  it('复制整行使用行内容并关闭菜单', () => {
    const p = props();
    render(<LogViewerOverlays {...p} />);

    fireEvent.click(screen.getByRole('menuitem', { name: '复制整行' }));

    expect(copyTextWithFeedback).toHaveBeenCalledWith('ERROR boom', '已复制整行');
    expect(p.onCloseContextMenu).toHaveBeenCalled();
  });

  it('以此过滤回传查询并关闭菜单', () => {
    const p = props();
    render(<LogViewerOverlays {...p} />);

    fireEvent.click(screen.getByRole('menuitem', { name: '以此过滤' }));

    expect(p.onAddLayer).toHaveBeenCalledWith(LayerType.FILTER, { query: 'ERROR boom' });
    expect(p.onCloseContextMenu).toHaveBeenCalled();
  });

  it('切换书签使用物理行号', () => {
    const p = props();
    render(<LogViewerOverlays {...p} />);

    fireEvent.click(screen.getByRole('menuitem', { name: '切换书签' }));

    expect(p.onToggleBookmark).toHaveBeenCalledWith(5);
    expect(p.onCloseContextMenu).toHaveBeenCalled();
  });

  it('行尚未解析时隐藏行操作并禁用行相关回退，避免回调收到未知索引', () => {
    const p = props({
      contextMenu: { x: 10, y: 20, text: '', lineContent: '', lineIndex: 0 },
      displayRows: new Map(),
    });
    const { container } = render(<LogViewerOverlays {...p} />);

    expect(screen.queryByRole('menuitem', { name: '切换书签' })).toBeNull();
    expect(screen.queryByRole('menuitem', { name: '复制整行' })).toBeNull();
    expect(screen.queryByRole('menuitem', { name: '复制整行（含行号）' })).toBeNull();
    expect(screen.queryByRole('menuitem', { name: '展开 JSON' })).toBeNull();
    expect(p.onToggleBookmark).not.toHaveBeenCalled();
    expect(container).toBeTruthy();
  });

  it('行内容不是 JSON 时即使选中文本是 JSON 也不提供展开 JSON', () => {
    const p = props({
      contextMenu: {
        x: 10,
        y: 20,
        text: '{"selected":true}',
        lineContent: 'plain log line',
        lineIndex: 0,
      },
    });
    render(<LogViewerOverlays {...p} />);

    expect(screen.getByRole('menuitem', { name: '复制选中内容' })).toBeTruthy();
    expect(screen.queryByRole('menuitem', { name: '展开 JSON' })).toBeNull();
  });

  it('展开 JSON 回传行号并关闭菜单', () => {
    const p = props({
      contextMenu: {
        x: 10,
        y: 20,
        text: '{"level":"ERROR"}',
        lineContent: '{"level":"ERROR"}',
        lineIndex: 3,
      },
      displayRows: new Map([
        [
          3,
          {
            kind: 'line' as const,
            index: 8,
            content: '{"level":"ERROR"}',
            segments: [],
            hidden: false,
          },
        ],
      ]),
    });
    render(<LogViewerOverlays {...p} />);

    fireEvent.click(screen.getByRole('menuitem', { name: '展开 JSON' }));

    expect(p.onExpandJson).toHaveBeenCalledWith(3);
    expect(p.onCloseContextMenu).toHaveBeenCalled();
  });

  it('JSON 浮层显示行内容并可关闭', () => {
    const p = props({
      contextMenu: null,
      expandedJsonLine: 0,
      displayRows: new Map([
        [
          0,
          {
            kind: 'line' as const,
            index: 5,
            content: '{"level":"ERROR"}',
            segments: [],
            hidden: false,
          },
        ],
      ]),
    });
    render(<LogViewerOverlays {...p} />);

    expect(screen.getByText('JSON 展开 (行 1)')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '关闭 JSON 展开' }));
    expect(p.onCloseJson).toHaveBeenCalled();
  });

  it('书签注释保存后关闭浮层', async () => {
    const p = props({
      contextMenu: null,
      commentPopover: { x: 10, y: 20, lineIndex: 5, comment: '旧注释' },
    });
    render(<LogViewerOverlays {...p} />);

    fireEvent.change(screen.getByLabelText('书签注释内容'), { target: { value: '新注释' } });
    fireEvent.click(screen.getByText('保存修改'));

    await waitFor(() => {
      expect(p.onUpdateBookmarkComment).toHaveBeenCalledWith(5, '新注释');
      expect(p.onCloseComment).toHaveBeenCalled();
    });
  });
});
