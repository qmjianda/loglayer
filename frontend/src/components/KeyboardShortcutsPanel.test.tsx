import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { KeyboardShortcutsPanel } from './KeyboardShortcutsPanel';
import { formatShortcut } from '../constants/shortcuts';

describe('KeyboardShortcutsPanel', () => {
  it('从统一注册表展示当前实现的快捷键', () => {
    render(<KeyboardShortcutsPanel isOpen onClose={() => undefined} />);

    expect(screen.getByText(formatShortcut('Mod+Shift+T'))).toBeTruthy();
    expect(screen.getByText('开始或停止文件监视')).toBeTruthy();
    expect(screen.getByText('向右分屏')).toBeTruthy();
    expect(screen.queryByText('选中当前行')).toBeNull();
    expect(screen.queryByText('收藏当前行')).toBeNull();
  });

  it('支持按描述搜索并过滤快捷键', () => {
    render(<KeyboardShortcutsPanel isOpen onClose={() => undefined} />);

    fireEvent.change(screen.getByPlaceholderText('搜索快捷键'), { target: { value: '分屏' } });

    expect(screen.getByText('向右分屏')).toBeTruthy();
    expect(screen.getByText('向下分屏')).toBeTruthy();
    expect(screen.queryByText('开始或停止文件监视')).toBeNull();
  });

  it('无匹配时显示明确提示', () => {
    render(<KeyboardShortcutsPanel isOpen onClose={() => undefined} />);

    fireEvent.change(screen.getByPlaceholderText('搜索快捷键'), {
      target: { value: '不存在的快捷键' },
    });

    expect(screen.getByText('没有匹配的快捷键')).toBeTruthy();
  });

  it('点击关闭按钮调用 onClose', () => {
    const onClose = vi.fn();
    render(<KeyboardShortcutsPanel isOpen onClose={onClose} />);

    fireEvent.click(screen.getByLabelText('关闭快捷键面板'));

    expect(onClose).toHaveBeenCalled();
  });
});
