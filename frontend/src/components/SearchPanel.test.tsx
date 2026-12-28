import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { SearchPanel } from './SearchPanel';

beforeEach(() => {
  localStorage.clear();
});

afterEach(cleanup);

const config = { regex: false, caseSensitive: false, wholeWord: false };
const noopSetConfig = () => {};

describe('SearchPanel 查询语义', () => {
  it('字面查询包含等号时不改写', () => {
    const onSearch = vi.fn();
    render(<SearchPanel onSearch={onSearch} config={config} setConfig={noopSetConfig} />);
    fireEvent.change(screen.getByPlaceholderText('搜索日志...'), {
      target: { value: 'status = 500' },
    });
    expect(onSearch).toHaveBeenLastCalledWith('status = 500');
  });

  it('字面查询包含 AND 时不改写成正则', () => {
    const onSearch = vi.fn();
    render(<SearchPanel onSearch={onSearch} config={config} setConfig={noopSetConfig} />);
    fireEvent.change(screen.getByPlaceholderText('搜索日志...'), {
      target: { value: 'A AND B' },
    });
    expect(onSearch).toHaveBeenLastCalledWith('A AND B');
  });

  it('外部查询变化时同步输入且不回写旧词', () => {
    const onSearch = vi.fn();
    const { rerender } = render(
      <SearchPanel
        onSearch={onSearch}
        config={config}
        setConfig={noopSetConfig}
        externalQuery="ERROR"
      />,
    );
    onSearch.mockClear();

    rerender(
      <SearchPanel
        onSearch={onSearch}
        config={config}
        setConfig={noopSetConfig}
        externalQuery="WARN"
      />,
    );

    const input = screen.getByPlaceholderText('搜索日志...') as HTMLInputElement;
    expect(input.value).toBe('WARN');
    expect(onSearch).not.toHaveBeenCalledWith('ERROR');
    expect(onSearch).not.toHaveBeenCalledWith('');
  });

  it('计数使用 1 基当前序号，不重复加一', () => {
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={config}
        setConfig={noopSetConfig}
        matchCount={75}
        currentIndex={10}
      />,
    );
    expect(screen.getByText('10 / 75')).toBeTruthy();
    expect(screen.queryByText('11 / 75')).toBeNull();
  });

  it('无当前匹配时显示 0/N', () => {
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={config}
        setConfig={noopSetConfig}
        matchCount={75}
        currentIndex={0}
      />,
    );
    expect(screen.getByText('0 / 75')).toBeTruthy();
  });
  it('onSearch 身份变化不回写当前词', () => {
    const first = vi.fn();
    const { rerender } = render(
      <SearchPanel
        onSearch={first}
        config={config}
        setConfig={noopSetConfig}
        externalQuery="ERROR"
      />,
    );
    first.mockClear();
    const second = vi.fn();
    rerender(
      <SearchPanel
        onSearch={second}
        config={config}
        setConfig={noopSetConfig}
        externalQuery="ERROR"
      />,
    );
    expect(first).not.toHaveBeenCalled();
    expect(second).not.toHaveBeenCalled();
  });
  it('旧版字符串搜索历史聚焦时正常展示，不崩溃', () => {
    // 旧版 useSearch 会把搜索历史写成字符串数组
    localStorage.setItem('loglayer_search_history', JSON.stringify(['ERROR', 'WARN']));
    render(<SearchPanel onSearch={vi.fn()} config={config} setConfig={noopSetConfig} />);

    fireEvent.focus(screen.getByPlaceholderText('搜索日志...'));

    expect(screen.getByText('ERROR')).toBeTruthy();
    expect(screen.getByText('WARN')).toBeTruthy();
  });

  it('搜索历史条目支持键盘选择且具备按钮语义', () => {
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
    const onSearch = vi.fn();
    render(<SearchPanel onSearch={onSearch} config={config} setConfig={noopSetConfig} />);
    fireEvent.focus(screen.getByPlaceholderText('搜索日志...'));

    const item = screen.getByRole('button', { name: /ERROR/ });
    expect(item.tabIndex).toBe(0);
    fireEvent.keyDown(item, { key: 'Enter' });
    expect(onSearch).toHaveBeenCalledWith('ERROR');
  });

  it('搜索历史删除按钮点击移除条目且不触发搜索', () => {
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
    const onSearch = vi.fn();
    render(<SearchPanel onSearch={onSearch} config={config} setConfig={noopSetConfig} />);
    fireEvent.focus(screen.getByPlaceholderText('搜索日志...'));
    onSearch.mockClear();

    const remove = screen.getByRole('button', { name: '删除该搜索历史' });
    expect(remove.getAttribute('type')).toBe('button');
    fireEvent.click(remove);
    expect(onSearch).not.toHaveBeenCalled();
    expect(screen.queryByText('ERROR')).toBeNull();
  });

  it('有匹配时隐藏搜索技巧，清空后恢复', () => {
    const { rerender } = render(
      <SearchPanel
        onSearch={vi.fn()}
        config={config}
        setConfig={noopSetConfig}
        matchCount={3}
        currentIndex={1}
      />,
    );
    expect(screen.queryByText('搜索技巧')).toBeNull();

    rerender(
      <SearchPanel onSearch={vi.fn()} config={config} setConfig={noopSetConfig} matchCount={0} />,
    );
    expect(screen.getByText('搜索技巧')).toBeTruthy();
  });

  it('Escape 清空本地搜索时不冒泡到全局 Escape 处理器', () => {
    const globalEscape = vi.fn();
    window.addEventListener('keydown', globalEscape);
    try {
      const onSearch = vi.fn();
      render(<SearchPanel onSearch={onSearch} config={config} setConfig={noopSetConfig} />);
      fireEvent.change(screen.getByPlaceholderText('搜索日志...'), {
        target: { value: 'ERROR' },
      });
      fireEvent.keyDown(screen.getByPlaceholderText('搜索日志...'), { key: 'Escape' });
      expect(onSearch).toHaveBeenLastCalledWith('');
      expect(globalEscape).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', globalEscape);
    }
  });

  it('后端 Rust 合法正则（内联标志/命名组）不显示无效提示', () => {
    const { rerender } = render(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        setConfig={noopSetConfig}
        externalQuery="(?i)ERROR"
      />,
    );
    expect(screen.queryByText('无效的正则表达式')).toBeNull();
    rerender(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        setConfig={noopSetConfig}
        externalQuery="(?P<word>ERROR)"
      />,
    );
    expect(screen.queryByText('无效的正则表达式')).toBeNull();
  });

  it('普通非法正则仍显示无效提示', () => {
    render(
      <SearchPanel
        onSearch={vi.fn()}
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        setConfig={noopSetConfig}
        externalQuery="["
      />,
    );
    expect(screen.getByText('无效的正则表达式')).toBeTruthy();
  });

  it('搜索折叠行开关默认关闭，可切换并写入搜索历史配置', () => {
    const setConfig = vi.fn();
    const onSearch = vi.fn();
    const { unmount } = render(
      <SearchPanel
        onSearch={onSearch}
        config={{ ...config, includeHidden: false }}
        setConfig={setConfig}
      />,
    );
    const toggle = screen.getByRole('button', { name: '搜索折叠行' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(toggle);
    const updater = setConfig.mock.calls[0][0] as (prev: typeof config) => {
      includeHidden?: boolean;
    };
    expect(updater(config)).toEqual({ ...config, includeHidden: true });
    unmount();

    render(
      <SearchPanel
        onSearch={onSearch}
        config={{ ...config, includeHidden: true }}
        setConfig={setConfig}
      />,
    );
    const pressed = screen.getByRole('button', { name: '搜索折叠行' });
    expect(pressed.getAttribute('aria-pressed')).toBe('true');
    const input = screen.getByPlaceholderText('搜索日志...');
    fireEvent.change(input, { target: { value: 'ERROR' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    const history = JSON.parse(localStorage.getItem('loglayer_search_history') ?? '[]');
    expect(history[0]?.config?.includeHidden).toBe(true);
  });

  it('未定义的 Alt 组合不切换选项且不阻止默认行为', () => {
    const setConfig = vi.fn();
    render(<SearchPanel onSearch={vi.fn()} config={config} setConfig={setConfig} />);
    const input = screen.getByPlaceholderText('搜索日志...');
    expect(fireEvent.keyDown(input, { key: 'x', code: 'KeyX', altKey: true })).toBe(true);
    expect(setConfig).not.toHaveBeenCalled();
  });

  it('Alt+C / Alt+W / Alt+R 切换选项并阻止默认输入', () => {
    const setConfig = vi.fn();
    render(<SearchPanel onSearch={vi.fn()} config={config} setConfig={setConfig} />);
    const input = screen.getByPlaceholderText('搜索日志...');
    const initial = { regex: false, caseSensitive: false, wholeWord: false };

    expect(fireEvent.keyDown(input, { key: 'ç', code: 'KeyC', altKey: true })).toBe(false);
    expect((setConfig.mock.calls[0][0] as any)(initial)).toEqual({
      ...initial,
      caseSensitive: true,
    });
    fireEvent.keyDown(input, { key: '∑', code: 'KeyW', altKey: true });
    expect((setConfig.mock.calls[1][0] as any)(initial)).toEqual({ ...initial, wholeWord: true });
    fireEvent.keyDown(input, { key: '®', code: 'KeyR', altKey: true });
    expect((setConfig.mock.calls[2][0] as any)(initial)).toEqual({ ...initial, regex: true });
  });
});
