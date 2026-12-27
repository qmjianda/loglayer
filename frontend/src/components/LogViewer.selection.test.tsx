import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, render } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(async () => null),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const baseProps = {
  totalLines: 10,
  fileId: 'f1',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  onAddLayer: vi.fn(),
};

describe('LogViewer 选中文本状态隔离', () => {
  it('面板失活时清空选中文本并移除全局 selection 监听', () => {
    const onSelectedTextChange = vi.fn();
    vi.spyOn(window, 'getSelection').mockReturnValue({
      toString: () => 'selected text',
    } as unknown as Selection);

    const { rerender } = render(
      <LogViewer {...baseProps} isActive onSelectedTextChange={onSelectedTextChange} />,
    );
    act(() => {
      window.dispatchEvent(new MouseEvent('mouseup'));
    });
    expect(onSelectedTextChange).toHaveBeenLastCalledWith('selected text');

    onSelectedTextChange.mockClear();
    rerender(
      <LogViewer {...baseProps} isActive={false} onSelectedTextChange={onSelectedTextChange} />,
    );
    expect(onSelectedTextChange).toHaveBeenCalledWith('');

    onSelectedTextChange.mockClear();
    act(() => {
      window.dispatchEvent(new MouseEvent('mouseup'));
    });
    expect(onSelectedTextChange).not.toHaveBeenCalledWith('selected text');
  });

  it('激活面板卸载时清空选中文本状态', () => {
    const onSelectedTextChange = vi.fn();
    const { unmount } = render(
      <LogViewer {...baseProps} isActive onSelectedTextChange={onSelectedTextChange} />,
    );
    unmount();
    expect(onSelectedTextChange).toHaveBeenCalledWith('');
  });
});
