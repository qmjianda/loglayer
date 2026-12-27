import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { BookmarkPopover } from './BookmarkPopover';

describe('BookmarkPopover 交互', () => {
  const baseProps = {
    x: 100,
    y: 100,
    lineIndex: 41,
    initialComment: '',
    onSave: vi.fn(),
    onRemove: vi.fn(),
    onClose: vi.fn(),
  };

  it('具备对话框语义与可访问名称', () => {
    render(<BookmarkPopover {...baseProps} />);
    expect(screen.getByRole('dialog', { name: '书签注释' })).toBeTruthy();
    expect(screen.getByLabelText('书签注释内容')).toBeTruthy();
  });

  it('Ctrl+Enter 保存，Escape 关闭', () => {
    const onSave = vi.fn();
    const onClose = vi.fn();
    render(<BookmarkPopover {...baseProps} onSave={onSave} onClose={onClose} />);

    const textarea = screen.getByLabelText('书签注释内容');
    fireEvent.change(textarea, { target: { value: '排查记录' } });
    fireEvent.keyDown(textarea, { key: 'Enter', ctrlKey: true });
    expect(onSave).toHaveBeenCalledWith('排查记录');

    fireEvent.keyDown(textarea, { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('靠近视口右下角时向视口内避让', async () => {
    const rectSpy = vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
      width: 280,
      height: 200,
      top: 0,
      left: 0,
      right: 280,
      bottom: 200,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    } as DOMRect);
    Object.defineProperty(window, 'innerWidth', { value: 320, configurable: true });
    Object.defineProperty(window, 'innerHeight', { value: 400, configurable: true });

    render(<BookmarkPopover {...baseProps} x={300} y={350} />);
    const dialog = screen.getByRole('dialog', { name: '书签注释' });

    await waitFor(() => {
      expect(dialog.style.left).toBe('32px');
      expect(dialog.style.top).toBe('192px');
    });
    rectSpy.mockRestore();
  });

  it('Escape 关闭注释浮层时不冒泡到全局 Escape 处理器', () => {
    const globalEscape = vi.fn();
    window.addEventListener('keydown', globalEscape);
    try {
      const onClose = vi.fn();
      render(<BookmarkPopover {...baseProps} onClose={onClose} />);
      const textarea = screen.getByLabelText('书签注释内容');
      fireEvent.keyDown(textarea, { key: 'Escape' });
      expect(onClose).toHaveBeenCalled();
      expect(globalEscape).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', globalEscape);
    }
  });

  it('焦点位于弹层按钮时 Escape 仍关闭且不触发全局处理器', () => {
    const globalEscape = vi.fn();
    window.addEventListener('keydown', globalEscape);
    try {
      const onClose = vi.fn();
      render(<BookmarkPopover {...baseProps} onClose={onClose} />);
      expect(screen.getByRole('dialog', { name: '书签注释' }).getAttribute('aria-modal')).toBe(
        'true',
      );
      const saveButton = screen.getByText('保存修改');
      saveButton.focus();
      fireEvent.keyDown(saveButton, { key: 'Escape' });
      expect(onClose).toHaveBeenCalledTimes(1);
      expect(globalEscape).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', globalEscape);
    }
  });

  it('关闭后把焦点归还到打开前的触发元素', () => {
    const Host = ({ open }: { open: boolean }) => (
      <>
        <button type="button">打开书签注释</button>
        {open && <BookmarkPopover {...baseProps} />}
      </>
    );
    const { rerender } = render(<Host open={false} />);
    const trigger = screen.getByText('打开书签注释');
    trigger.focus();
    expect(document.activeElement).toBe(trigger);

    rerender(<Host open />);
    expect(document.activeElement).toBe(screen.getByLabelText('书签注释内容'));

    rerender(<Host open={false} />);
    expect(document.activeElement).toBe(trigger);
  });
});
