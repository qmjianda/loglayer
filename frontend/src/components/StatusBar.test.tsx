import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { ComponentProps } from 'react';
import { StatusBar } from './StatusBar';
import { SettingsProvider } from '../hooks/useSettings';

afterEach(cleanup);

const renderBar = (props: Partial<ComponentProps<typeof StatusBar>> = {}) =>
  render(
    <SettingsProvider>
      <StatusBar
        lines={100}
        totalLines={100}
        size={1024}
        searchMatchCount={3}
        currentLine={42}
        hasActiveFile
        onGoToLine={vi.fn()}
        onOpenSettings={vi.fn()}
        onOpenShortcuts={vi.fn()}
        {...props}
      />
    </SettingsProvider>,
  );

describe('StatusBar', () => {
  it('展示真实行号信息并支持点击跳转', () => {
    const onGoToLine = vi.fn();
    renderBar({ onGoToLine });

    const lineButton = screen.getByTitle('跳转到行 (Ctrl+G)');
    expect(lineButton.textContent).toContain('行 42');

    fireEvent.click(lineButton);
    expect(onGoToLine).toHaveBeenCalled();
  });

  it('展示选中统计并移除伪 Tab Size / 固定列号', () => {
    renderBar({ selectionStats: { lines: 2, chars: 18 } });

    expect(screen.getByText('已选 2 行 · 18 字符')).toBeTruthy();
    expect(screen.queryByText(/Tab Size/)).toBeNull();
    expect(screen.queryByText(/Col 1/)).toBeNull();
  });

  it('编码为只读说明，不渲染成伪下拉', () => {
    renderBar();

    const encoding = screen.getByText('UTF-8');
    expect(encoding.getAttribute('title')).toContain('UTF-8');
    expect(encoding.className).not.toContain('cursor-pointer');
  });

  it('无选中文本时不显示选中统计', () => {
    renderBar({ selectionStats: null });
    expect(screen.queryByText(/已选/)).toBeNull();
  });

  it('搜索匹配计数使用中文文案', () => {
    renderBar({ searchMatchCount: 1234 });
    expect(screen.getByText('1,234 条匹配')).toBeTruthy();
    expect(screen.queryByText(/matches/)).toBeNull();
  });
});
