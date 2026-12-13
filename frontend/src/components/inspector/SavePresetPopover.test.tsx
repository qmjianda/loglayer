import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { SavePresetPopover } from './SavePresetPopover';

describe('SavePresetPopover', () => {
  it('输入名称确认后回调并关闭', () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();
    render(<SavePresetPopover onConfirm={onConfirm} onClose={onClose} />);

    fireEvent.change(screen.getByPlaceholderText('输入预设名称...'), {
      target: { value: '排错预设' },
    });
    fireEvent.click(screen.getByText('确认'));

    expect(onConfirm).toHaveBeenCalledWith('排错预设');
    expect(onClose).toHaveBeenCalled();
  });

  it('空名称时确认按钮禁用', () => {
    render(<SavePresetPopover onConfirm={vi.fn()} onClose={vi.fn()} />);

    expect((screen.getByText('确认') as HTMLButtonElement).disabled).toBe(true);
  });

  it('取消或 Escape 关闭且不保存', () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();
    render(<SavePresetPopover onConfirm={onConfirm} onClose={onClose} />);

    fireEvent.click(screen.getByText('取消'));
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(screen.getByPlaceholderText('输入预设名称...'), { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(onConfirm).not.toHaveBeenCalled();
  });
});
