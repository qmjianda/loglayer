import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { useState } from 'react';
import { SettingsPanel } from './SettingsPanel';
import { KeyboardShortcutsPanel } from './KeyboardShortcutsPanel';
import { CommandPalette, type Command } from './CommandPalette';
import { DebugOverlay } from './DebugOverlay';
import { SettingsProvider } from '../hooks/useSettings';

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
});

const renderSettings = (onClose = vi.fn()) =>
  render(
    <SettingsProvider>
      <SettingsPanel isOpen onClose={onClose} />
    </SettingsProvider>,
  );

describe('模态面板可访问性', () => {
  it('设置面板暴露模态对话框语义并支持 Escape/关闭按钮', () => {
    const onClose = vi.fn();
    renderSettings(onClose);

    const dialog = screen.getByRole('dialog', { name: '设置' });
    expect(dialog.getAttribute('aria-modal')).toBe('true');

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);

    onClose.mockClear();
    fireEvent.click(screen.getByRole('button', { name: '关闭设置' }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('快捷键面板暴露模态对话框语义，打开即聚焦搜索框并可 Escape 关闭', async () => {
    const onClose = vi.fn();
    render(<KeyboardShortcutsPanel isOpen onClose={onClose} />);

    const dialog = screen.getByRole('dialog', { name: '键盘快捷键' });
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByPlaceholderText('搜索快捷键'));
    });

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('命令面板暴露模态对话框语义，打开即聚焦搜索框并可 Escape 关闭', async () => {
    const commands: Command[] = [
      {
        id: 'test.command',
        label: '测试命令',
        category: '测试',
        action: vi.fn(),
      },
    ];
    const onClose = vi.fn();
    render(<CommandPalette commands={commands} isOpen onClose={onClose} />);

    const dialog = screen.getByRole('dialog', { name: '命令面板' });
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByPlaceholderText('搜索命令…'));
    });

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('诊断浮层暴露模态对话框语义并支持 Escape/关闭按钮', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    );
    const onClose = vi.fn();
    render(<DebugOverlay visible onClose={onClose} />);

    const dialog = screen.getByRole('dialog', { name: /Debug Overlay/ });
    expect(dialog.getAttribute('aria-modal')).toBe('true');

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);

    onClose.mockClear();
    fireEvent.click(screen.getByRole('button', { name: '关闭' }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('关闭对话框后焦点归还到触发按钮', async () => {
    const Harness = () => {
      const [open, setOpen] = useState(false);
      return (
        <SettingsProvider>
          <button type="button" onClick={() => setOpen(true)}>
            打开设置
          </button>
          <SettingsPanel isOpen={open} onClose={() => setOpen(false)} />
        </SettingsProvider>
      );
    };

    render(<Harness />);
    const trigger = screen.getByRole('button', { name: '打开设置' });
    trigger.focus();
    fireEvent.click(trigger);
    expect(screen.getByRole('dialog', { name: '设置' })).toBeTruthy();

    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => {
      expect(screen.queryByRole('dialog', { name: '设置' })).toBeNull();
      expect(document.activeElement).toBe(trigger);
    });
  });
});
