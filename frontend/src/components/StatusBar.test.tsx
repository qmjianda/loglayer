import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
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
        encoding="utf-8"
        encodingLabel="UTF-8"
        encodingSource="bom"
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

  it('编码控件为真实选择器并展示自动检测结果', () => {
    const onEncodingChange = vi.fn();
    renderBar({
      encoding: 'gbk',
      encodingLabel: 'GBK',
      encodingSource: 'detected',
      onEncodingChange,
    });

    const select = screen.getByLabelText('文件编码') as HTMLSelectElement;
    expect(select.tagName).toBe('SELECT');
    expect(select.value).toBe('auto');
    expect(select.options[select.selectedIndex].textContent).toContain('自动检测 (GBK)');
    expect(select.className).toContain('cursor-pointer');
    expect(screen.getByRole('option', { name: 'GB18030' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'UTF-16 LE' })).toBeTruthy();

    fireEvent.change(select, { target: { value: 'utf-16-le' } });
    expect(onEncodingChange).toHaveBeenCalledWith('utf-16-le');
  });

  it('手动覆盖时显示所选编码', () => {
    renderBar({
      encoding: 'gbk',
      encodingLabel: 'GBK',
      encodingSource: 'user',
      onEncodingChange: vi.fn(),
    });

    const select = screen.getByLabelText('文件编码') as HTMLSelectElement;
    expect(select.value).toBe('gbk');
  });

  it('后端拒绝编码切换时恢复原选择', async () => {
    const onEncodingChange = vi.fn().mockResolvedValue(false);
    renderBar({
      encoding: 'gbk',
      encodingLabel: 'GBK',
      encodingSource: 'detected',
      onEncodingChange,
    });

    const select = screen.getByLabelText('文件编码') as HTMLSelectElement;
    fireEvent.change(select, { target: { value: 'utf-8' } });
    await waitFor(() => expect(onEncodingChange).toHaveBeenCalledWith('utf-8'));
    expect(select.value).toBe('auto');
  });

  it('无选中文本时不显示选中统计', () => {
    renderBar({ selectionStats: null });
    expect(screen.queryByText(/已选/)).toBeNull();
  });

  it('行数与文件大小使用中文标签，不混用英文', () => {
    renderBar({ lines: 100, totalLines: 100, size: 1536 });
    expect(screen.getByText('100 行')).toBeTruthy();
    expect(screen.getByText('大小：1.5 KB')).toBeTruthy();
    expect(screen.queryByText(/Lines/)).toBeNull();
    expect(screen.queryByText(/Size:/)).toBeNull();
  });

  it('搜索匹配计数使用中文文案', () => {
    renderBar({ searchMatchCount: 1234 });
    expect(screen.getByText('1,234 条匹配')).toBeTruthy();
    expect(screen.queryByText(/matches/)).toBeNull();
  });

  it('展示可见命中/原始总行与隐藏段数，不暴露显示行数', () => {
    const { rerender } = renderBar({
      lines: 1458,
      totalLines: 20000,
      hiddenRunCount: 1358,
    });
    expect(screen.getByTestId('status-line-counts').textContent).toBe('1,458/20,000');
    expect(screen.getByTestId('status-hidden-runs').textContent).toBe('隐藏 1,358 段');
    expect(screen.queryByText(/显示/)).toBeNull();

    // 展开/折叠改变宿主显示行数但状态栏计数仍保持同一组 props
    rerender(
      <SettingsProvider>
        <StatusBar
          lines={1458}
          totalLines={20000}
          hiddenRunCount={1358}
          size={1024}
          hasActiveFile
          encoding="utf-8"
          encodingLabel="UTF-8"
          encodingSource="bom"
          onGoToLine={vi.fn()}
          onOpenSettings={vi.fn()}
          onOpenShortcuts={vi.fn()}
        />
      </SettingsProvider>,
    );
    expect(screen.getByTestId('status-line-counts').textContent).toBe('1,458/20,000');
    expect(screen.getByTestId('status-hidden-runs').textContent).toBe('隐藏 1,358 段');
  });

  it('无隐藏段时不显示隐藏段计数，当前行显示物理行号', () => {
    renderBar({ hiddenRunCount: 0, currentLine: 17777 });
    expect(screen.queryByTestId('status-hidden-runs')).toBeNull();
    expect(screen.getByTitle('跳转到行 (Ctrl+G)').textContent).toContain('行 17777');
  });
});
