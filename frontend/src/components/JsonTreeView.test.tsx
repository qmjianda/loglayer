import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { JsonTreeView } from './JsonTreeView';

const copyTextWithFeedback = vi.fn();

vi.mock('../utils/clipboard', () => ({
  copyTextWithFeedback: (...args: unknown[]) => copyTextWithFeedback(...args),
}));

describe('JsonTreeView', () => {
  const json = JSON.stringify({ name: 'app', nested: { level: 2 }, ok: true });

  it('节点可键盘展开/折叠', () => {
    render(<JsonTreeView jsonString={json} />);
    const nested = screen.getByText('nested:').closest('[role="treeitem"]')!;
    expect(nested.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText('level:')).toBeTruthy();

    fireEvent.keyDown(nested, { key: 'Enter' });
    expect(nested.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('level:')).toBeNull();
  });

  it('嵌套节点键盘操作不冒泡影响祖先节点', () => {
    const deep = JSON.stringify({ outer: { inner: { leaf: 1 } } });
    render(<JsonTreeView jsonString={deep} />);
    const outer = screen.getByText('outer:').closest('[role="treeitem"]')!;
    const inner = screen.getByText('inner:').closest('[role="treeitem"]')!;
    const leaf = screen.getByText('leaf:').closest('[role="treeitem"]')!;
    expect(outer.getAttribute('aria-expanded')).toBe('true');
    expect(inner.getAttribute('aria-expanded')).toBe('true');

    // Enter 仅折叠 inner，不应冒泡折叠 outer
    fireEvent.keyDown(inner, { key: 'Enter' });
    expect(outer.getAttribute('aria-expanded')).toBe('true');
    expect(inner.getAttribute('aria-expanded')).toBe('false');

    // 重新展开 inner，再对叶子按 ArrowLeft 不应折叠任何祖先
    fireEvent.keyDown(inner, { key: 'Enter' });
    expect(inner.getAttribute('aria-expanded')).toBe('true');
    fireEvent.keyDown(leaf, { key: 'ArrowLeft' });
    expect(outer.getAttribute('aria-expanded')).toBe('true');
    expect(inner.getAttribute('aria-expanded')).toBe('true');
  });

  it('复制叶子值', () => {
    copyTextWithFeedback.mockClear();
    render(<JsonTreeView jsonString={json} />);
    fireEvent.click(screen.getByRole('button', { name: '复制 name 的值' }));
    expect(copyTextWithFeedback).toHaveBeenCalledWith('app', '已复制值');
  });

  it('非法 JSON 显示中文错误', () => {
    render(<JsonTreeView jsonString="{bad" />);
    expect(screen.getByText('JSON 格式无效')).toBeTruthy();
  });
});
