import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { FoldPlaceholderRow } from './FoldPlaceholderRow';
import { LOG_VIEWER_COLORS } from '../../theme';

afterEach(cleanup);

const baseProps = {
  runStart: 0,
  runLen: 11,
  lineHeight: 20,
  gutterWidth: 80,
  showLineNumbers: true,
  showVirtualLineNumbers: true,
  fontSize: 12,
  fontFamily: 'monospace',
  rawLineCount: 20000,
  visibleLineCount: 1458,
  colors: LOG_VIEWER_COLORS.DARK,
  displayIndex: 0,
};

describe('FoldPlaceholderRow 前导折叠占位行', () => {
  it('只显示紧凑 ⋯ 指示与起始物理行号，不显示行数/范围/提示文案', () => {
    const { container } = render(<FoldPlaceholderRow {...baseProps} onExpand={vi.fn()} />);
    const row = container.querySelector('.log-fold-placeholder');
    expect(row).toBeTruthy();
    expect(container.querySelector('.log-row')).toBeNull();
    expect(row?.getAttribute('role')).toBe('button');
    expect(row?.getAttribute('tabindex')).toBe('0');
    expect(row?.getAttribute('aria-expanded')).toBe('false');
    const text = row?.textContent ?? '';
    expect(text).toContain('⋯');
    expect(text).toContain('1'); // 起始物理行号 0 + 1
    expect(text).not.toMatch(/行被过滤/);
    expect(text).not.toContain('物理行');
    expect(text).not.toContain('点击展开');
    expect(text).not.toContain('11');
  });

  it('aria-label/title 提供隐藏行数与物理范围', () => {
    render(<FoldPlaceholderRow {...baseProps} runStart={12} runLen={8} onExpand={vi.fn()} />);
    const row = screen.getByRole('button');
    expect(row.getAttribute('aria-label')).toContain('8');
    expect(row.getAttribute('aria-label')).toContain('13');
    expect(row.getAttribute('aria-label')).toContain('20');
    expect(row.getAttribute('title')).toContain('8');
    expect(row.getAttribute('title')).toContain('13');
  });

  it('点击与 Enter/Space 展开该隐藏段', () => {
    const onExpand = vi.fn();
    render(<FoldPlaceholderRow {...baseProps} runStart={0} onExpand={onExpand} />);
    const row = screen.getByRole('button');
    fireEvent.click(row);
    expect(onExpand).toHaveBeenLastCalledWith(0);

    fireEvent.keyDown(row, { key: 'Enter' });
    expect(onExpand).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(row, { key: ' ' });
    expect(onExpand).toHaveBeenCalledTimes(3);
    expect(onExpand).toHaveBeenLastCalledWith(0);
  });

  it('使用语义主题色与独立占位背景', () => {
    const { container } = render(<FoldPlaceholderRow {...baseProps} onExpand={vi.fn()} />);
    const row = container.querySelector('.log-fold-placeholder') as HTMLElement;
    expect(row.style.backgroundColor).toBeTruthy();
    expect(row.className).toContain('log-fold-placeholder');
    expect(row.className).not.toContain('log-row');
  });
});
