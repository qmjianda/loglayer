import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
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
