import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CommandPalette, type Command } from './CommandPalette';

const commands: Command[] = [
  {
    id: 'panel.splitRight',
    label: '向右分屏',
    shortcut: 'Ctrl + \\',
    category: '面板',
    action: vi.fn(),
  },
  {
    id: 'panel.splitDown',
    label: '向下分屏',
    shortcut: 'Ctrl + Shift + \\',
    category: '面板',
    action: vi.fn(),
  },
  {
    id: 'settings.open',
    label: '打开设置',
    shortcut: 'Ctrl + ,',
    category: '设置',
    action: vi.fn(),
  },
];

describe('CommandPalette', () => {
  it('使用中文搜索占位与空结果提示', () => {
    render(<CommandPalette commands={commands} isOpen onClose={() => undefined} />);

    const input = screen.getByPlaceholderText('搜索命令…');
    expect(input).toBeTruthy();

    fireEvent.change(input, { target: { value: '不存在的命令' } });
    expect(screen.getByText('没有找到匹配的命令')).toBeTruthy();
  });

  it('按关键词过滤命令并执行', () => {
    const onClose = vi.fn();
    render(<CommandPalette commands={commands} isOpen onClose={onClose} />);

    fireEvent.change(screen.getByPlaceholderText('搜索命令…'), { target: { value: '分屏' } });
    expect(screen.getByText('向右分屏')).toBeTruthy();
    expect(screen.getByText('向下分屏')).toBeTruthy();
    expect(screen.queryByText('打开设置')).toBeNull();

    fireEvent.click(screen.getByText('向右分屏'));
    expect(commands[0].action).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalled();
  });

  it('首个匹配命令被禁用时默认选中首个可用命令并支持直接 Enter 执行', async () => {
    const disabledAction = vi.fn();
    const enabledAction = vi.fn();
    const mixed: Command[] = [
      {
        id: 'disabled.first',
        label: '面板禁用项',
        category: '面板',
        action: disabledAction,
        enabled: false,
      },
      { id: 'enabled.second', label: '面板可用项', category: '面板', action: enabledAction },
    ];
    render(<CommandPalette commands={mixed} isOpen onClose={() => undefined} />);
    const input = screen.getByPlaceholderText('搜索命令…');
    fireEvent.change(input, { target: { value: '面板' } });

    const enabledButton = screen.getByText('面板可用项').closest('button') as HTMLButtonElement;
    await waitFor(() => expect(enabledButton.getAttribute('aria-selected')).toBe('true'));

    fireEvent.keyDown(input, { key: 'Enter' });
    expect(disabledAction).not.toHaveBeenCalled();
    expect(enabledAction).toHaveBeenCalledTimes(1);
  });

  it('键盘移动选中项时自动滚动到可见区域', () => {
    const original = HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView = vi.fn();
    try {
      const many: Command[] = Array.from({ length: 20 }, (_, i) => ({
        id: `cmd-${i}`,
        label: `命令${i}`,
        category: i < 10 ? '组一' : '组二',
        action: vi.fn(),
      }));
      render(<CommandPalette commands={many} isOpen onClose={() => undefined} />);
      const input = screen.getByPlaceholderText('搜索命令…');
      const second = screen.getByText('命令1').closest('button') as HTMLElement;
      const targetScroll = vi.fn();
      second.scrollIntoView = targetScroll;

      fireEvent.keyDown(input, { key: 'ArrowDown' });

      expect(second.getAttribute('aria-selected')).toBe('true');
      expect(targetScroll).toHaveBeenCalledWith({ block: 'nearest' });
    } finally {
      if (original) HTMLElement.prototype.scrollIntoView = original;
      else delete (HTMLElement.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
  });

  it('禁用命令不可执行', () => {
    const action = vi.fn();
    const withDisabled: Command[] = [
      ...commands,
      { id: 'file.copyPath', label: '复制文件路径', category: '文件', action, enabled: false },
    ];
    render(<CommandPalette commands={withDisabled} isOpen onClose={() => undefined} />);

    fireEvent.change(screen.getByPlaceholderText('搜索命令…'), { target: { value: '复制' } });
    fireEvent.click(screen.getByText('复制文件路径'));

    expect(action).not.toHaveBeenCalled();
  });
});
