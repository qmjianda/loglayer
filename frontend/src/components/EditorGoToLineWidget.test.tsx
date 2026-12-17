import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { EditorGoToLineWidget } from './EditorGoToLineWidget';

afterEach(cleanup);

describe('EditorGoToLineWidget', () => {
  it('预填当前行并全选', () => {
    render(
      <EditorGoToLineWidget totalLines={100} currentLine={42} onGo={vi.fn()} onClose={vi.fn()} />,
    );
    const input = screen.getByRole('textbox', { name: '跳转到行' }) as HTMLInputElement;
    expect(input.value).toBe('42');
    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe(2);
  });

  it('越界显示错误并阻止 Enter 跳转', () => {
    const onGo = vi.fn();
    render(<EditorGoToLineWidget totalLines={100} onGo={onGo} onClose={vi.fn()} />);
    const input = screen.getByRole('textbox', { name: '跳转到行' });

    fireEvent.change(input, { target: { value: '101' } });
    expect(screen.getByText('行号必须在 1 到 100 之间')).toBeTruthy();
    expect(input.getAttribute('aria-invalid')).toBe('true');

    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onGo).not.toHaveBeenCalled();
  });

  it('合法行号 Enter 跳转，Escape 关闭', () => {
    const onGo = vi.fn();
    const onClose = vi.fn();
    render(<EditorGoToLineWidget totalLines={100} onGo={onGo} onClose={onClose} />);
    const input = screen.getByRole('textbox', { name: '跳转到行' });

    fireEvent.change(input, { target: { value: '50' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onGo).toHaveBeenCalledWith(50);

    fireEvent.keyDown(input, { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('Escape 关闭跳转浮层时不冒泡到全局 Escape 处理器', () => {
    const globalEscape = vi.fn();
    window.addEventListener('keydown', globalEscape);
    try {
      const onClose = vi.fn();
      render(<EditorGoToLineWidget totalLines={100} onGo={vi.fn()} onClose={onClose} />);
      const input = screen.getByRole('textbox', { name: '跳转到行' });
      fireEvent.keyDown(input, { key: 'Escape' });
      expect(onClose).toHaveBeenCalled();
      expect(globalEscape).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', globalEscape);
    }
  });
});
