import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { SearchInput } from './SearchInput';
import { SearchPanel } from './SearchPanel';
import { KeyboardShortcutsPanel } from './KeyboardShortcutsPanel';
import { SavePresetPopover } from './inspector/SavePresetPopover';
import { SettingsPanel } from './SettingsPanel';
import { SettingsProvider } from '../hooks/useSettings';
import { ToastContainer } from './common/Toast';

afterEach(() => {
  cleanup();
  localStorage.clear();
});

describe('表单可访问名称', () => {
  it('SearchInput 输入与三个开关有显式 aria-label', () => {
    render(<SearchInput value="" onChange={vi.fn()} config={{}} onConfigChange={vi.fn()} />);

    expect(screen.getByPlaceholderText('搜索...').getAttribute('aria-label')).toBe('搜索...');
    const labels = screen.getAllByRole('button').map((button) => button.getAttribute('aria-label'));
    expect(labels).toEqual(['区分大小写', '全字匹配', '使用正则表达式']);
  });

  it('SearchInput 选项开关暴露按钮语义与 aria-pressed 状态', () => {
    const onConfigChange = vi.fn();
    render(
      <SearchInput
        value=""
        onChange={vi.fn()}
        config={{ regex: true, caseSensitive: false, wholeWord: true }}
        onConfigChange={onConfigChange}
      />,
    );

    for (const [name, pressed] of [
      ['区分大小写', 'false'],
      ['全字匹配', 'true'],
      ['使用正则表达式', 'true'],
    ] as const) {
      const button = screen.getByRole('button', { name });
      expect(button.getAttribute('type')).toBe('button');
      expect(button.getAttribute('aria-pressed')).toBe(pressed);
    }

    fireEvent.click(screen.getByRole('button', { name: '区分大小写' }));
    expect(onConfigChange.mock.calls[0][0]).toEqual({
      regex: true,
      caseSensitive: true,
      wholeWord: true,
    });
  });

  it('搜索面板输入有 aria-label', () => {
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: false, caseSensitive: false, wholeWord: false }}
        setConfig={vi.fn()}
      />,
    );
    expect(screen.getByPlaceholderText('搜索日志...').getAttribute('aria-label')).toBe('搜索日志');
  });

  it('搜索面板选项开关暴露可访问名称、按钮类型与 aria-pressed', () => {
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: true, caseSensitive: false, wholeWord: true }}
        setConfig={vi.fn()}
      />,
    );

    for (const [name, pressed] of [
      ['区分大小写', 'false'],
      ['全字匹配', 'true'],
      ['使用正则表达式', 'true'],
    ] as const) {
      const button = screen.getByRole('button', { name });
      expect(button.getAttribute('type')).toBe('button');
      expect(button.getAttribute('aria-pressed')).toBe(pressed);
    }
  });

  it('搜索历史删除按钮暴露可访问名称与按钮类型', () => {
    localStorage.setItem(
      'loglayer_search_history',
      JSON.stringify([
        {
          query: 'ERROR',
          timestamp: Date.now(),
          config: { regex: false, caseSensitive: false, wholeWord: false },
        },
      ]),
    );
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: false, caseSensitive: false, wholeWord: false }}
        setConfig={vi.fn()}
      />,
    );
    fireEvent.focus(screen.getByPlaceholderText('搜索日志...'));
    const remove = screen.getByRole('button', { name: '删除该搜索历史' });
    expect(remove.getAttribute('type')).toBe('button');
  });

  it('快捷键搜索输入有 aria-label', () => {
    render(<KeyboardShortcutsPanel isOpen onClose={vi.fn()} />);
    expect(screen.getByPlaceholderText('搜索快捷键').getAttribute('aria-label')).toBe('搜索快捷键');
  });

  it('保存预设名称输入有 aria-label', () => {
    render(<SavePresetPopover onConfirm={vi.fn()} onClose={vi.fn()} />);
    expect(screen.getByPlaceholderText('输入预设名称...').getAttribute('aria-label')).toBe(
      '预设名称',
    );
  });

  it('设置数字输入可通过名称定位', () => {
    render(
      <SettingsProvider>
        <SettingsPanel isOpen onClose={vi.fn()} onOpenShortcuts={vi.fn()} />
        <ToastContainer />
      </SettingsProvider>,
    );
    expect(screen.getByRole('spinbutton', { name: '字体大小' })).toBeTruthy();
  });
});
