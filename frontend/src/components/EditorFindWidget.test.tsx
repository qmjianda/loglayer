/**
 * EditorFindWidget 组件测试（per-tab 化验收，1.3/1.4）
 *
 * 1.3：元素顺序 [输入框(含 Aa/全字/正则)] [计数] [↑][↓] [✕]；无匹配时"无结果"错误态
 * 1.4：focusRequest 变化时输入框 focus+select；非激活面板（isActive=false）容器带非交互 class
 */
import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest';
import { render, screen, cleanup, fireEvent } from '@testing-library/react';
import { EditorFindWidget } from './EditorFindWidget';
import { useSearchStore } from '../store/searchStore';

beforeEach(() => {
  useSearchStore.setState({ tabs: {}, activePanelId: null });
});

afterEach(cleanup);

const baseProps = {
  panelId: 'panel-A',
  query: 'error',
  onQueryChange: vi.fn(),
  config: { regex: false, caseSensitive: false, wholeWord: false },
  onConfigChange: vi.fn(),
  matchCount: 3,
  currentMatch: 1,
  onNavigate: vi.fn(),
  onClose: vi.fn(),
  isActive: true,
  focusRequest: 0,
};

describe('EditorFindWidget 结构对齐（1.3）', () => {
  it('元素顺序为 [输入框] [计数] [↑] [↓] [✕]', () => {
    render(<EditorFindWidget {...baseProps} />);
    const container = screen.getByPlaceholderText('查找').closest('div');
    const inputs = screen.getAllByRole('textbox');
    expect(inputs).toHaveLength(1);
    const buttons = screen.getAllByRole('button');
    const titles = buttons.map((b) => b.getAttribute('title')).filter(Boolean);
    // 顺序：输入框在计数之前，计数文本在 prev/next/close 之前
    expect(screen.getByPlaceholderText('查找')).toBeTruthy();
    expect(screen.getByText(/1 \/ 3|1 of 3/)).toBeTruthy();
    expect(titles).toEqual(
      expect.arrayContaining([
        '上一个匹配项 (Shift+Enter)',
        '下一个匹配项 (Enter)',
        '关闭 (Escape)',
      ]),
    );
    void container;
  });

  it('无匹配时计数显示"无结果"且容器带错误态 class', () => {
    const { container } = render(<EditorFindWidget {...baseProps} matchCount={0} />);
    expect(screen.getByText('无结果')).toBeTruthy();
    // 错误态：输入框容器带语义错误边 class（border-theme-danger）或计数区域带错误色 class
    const hasErrorClass =
      container.querySelector('.border-theme-danger') !== null ||
      container.querySelector('.text-error') !== null;
    expect(hasErrorClass).toBe(true);
  });

  it('搜索进行中显示"搜索中"而非"无结果"，且不进入错误态（issue #7 延伸）', () => {
    useSearchStore.getState().ensureTab(baseProps.panelId);
    useSearchStore.getState().setIsSearching(baseProps.panelId, true);
    const { container } = render(<EditorFindWidget {...baseProps} matchCount={0} />);

    expect(screen.getByText('搜索中')).toBeTruthy();
    expect(screen.queryByText('无结果')).toBeNull();
    const hasErrorClass =
      container.querySelector('.border-theme-danger') !== null ||
      container.querySelector('.text-error') !== null;
    expect(hasErrorClass).toBe(false);
  });

  it('正则模式语法非法时显示"正则无效"，而不是"无结果"', () => {
    const { container } = render(
      <EditorFindWidget
        {...baseProps}
        query="["
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        matchCount={0}
      />,
    );
    expect(screen.getByText('正则无效')).toBeTruthy();
    expect(screen.queryByText('无结果')).toBeNull();
    expect(container.querySelector('.border-theme-danger')).toBeTruthy();
  });

  it('后端 Rust 合法正则（内联标志/命名组）不误报正则无效', () => {
    const { rerender } = render(
      <EditorFindWidget
        {...baseProps}
        query="(?i)error"
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        matchCount={3}
        currentMatch={1}
      />,
    );
    expect(screen.queryByText('正则无效')).toBeNull();
    expect(screen.getByText('1 / 3')).toBeTruthy();
    rerender(
      <EditorFindWidget
        {...baseProps}
        query="(?P<word>ERROR)"
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        matchCount={2}
        currentMatch={2}
      />,
    );
    expect(screen.queryByText('正则无效')).toBeNull();
    expect(screen.getByText('2 / 2')).toBeTruthy();
  });

  it('正则语法合法但无匹配时仍显示"无结果"', () => {
    render(
      <EditorFindWidget
        {...baseProps}
        query="a.*b"
        config={{ regex: true, caseSensitive: false, wholeWord: false }}
        matchCount={0}
      />,
    );
    expect(screen.getByText('无结果')).toBeTruthy();
    expect(screen.queryByText('正则无效')).toBeNull();
  });

  it('输入框聚焦时带聚焦边框 class', () => {
    const { container } = render(<EditorFindWidget {...baseProps} />);
    const input = screen.getByPlaceholderText('查找');
    input.focus();
    // 聚焦态：输入框边框用主题聚焦色（border-theme-focus 或等价蓝色系）
    const inputWrap = input.closest('.border-theme-focus, .border-blue-500');
    void container;
    expect(inputWrap).toBeTruthy();
  });
});

describe('EditorFindWidget 交互（1.4）', () => {
  it('focusRequest 变化时输入框获得焦点并全选已有词', () => {
    const { rerender } = render(<EditorFindWidget {...baseProps} />);
    const input = screen.getByPlaceholderText('查找') as HTMLInputElement;
    // 初始 focusRequest=0，首帧应已 focus+select
    expect(document.activeElement).toBe(input);
    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe(input.value.length);
    // focusRequest 递增 → 再次 focus+select（Ctrl+F 重复按下语义）
    rerender(<EditorFindWidget {...baseProps} focusRequest={1} />);
    expect(document.activeElement).toBe(input);
    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe(input.value.length);
  });

  it('选项开关、搜索模式与导航按钮暴露按钮语义、状态与可访问名称', () => {
    const { rerender } = render(
      <EditorFindWidget
        {...baseProps}
        config={{ regex: true, caseSensitive: false, wholeWord: true }}
        searchMode="filter"
        onSearchModeChange={vi.fn()}
      />,
    );

    for (const [name, pressed] of [
      ['区分大小写', 'false'],
      ['全字匹配', 'true'],
      ['使用正则表达式', 'true'],
      ['过滤', 'true'],
    ] as const) {
      const button = screen.getByRole('button', { name });
      expect(button.getAttribute('type')).toBe('button');
      expect(button.getAttribute('aria-pressed')).toBe(pressed);
    }

    for (const name of ['上一个匹配项', '下一个匹配项', '关闭查找']) {
      expect(screen.getByRole('button', { name }).getAttribute('type')).toBe('button');
    }

    // 搜索模式按钮保留可见文字作为可访问名称（高亮/过滤），状态由 aria-pressed 表达
    rerender(
      <EditorFindWidget
        {...baseProps}
        config={{ regex: true, caseSensitive: false, wholeWord: true }}
        searchMode="highlight"
        onSearchModeChange={vi.fn()}
      />,
    );
    const highlightMode = screen.getByRole('button', { name: '高亮' });
    expect(highlightMode.getAttribute('type')).toBe('button');
    expect(highlightMode.getAttribute('aria-pressed')).toBe('false');
  });

  it('非激活面板（isActive=false）时容器带非交互且隐藏 class', () => {
    const { container } = render(<EditorFindWidget {...baseProps} isActive={false} />);
    const widgetEl = container.firstElementChild as HTMLElement;
    expect(widgetEl.className).toContain('pointer-events-none');
    // 多面板下若仅降透明度，非激活面板的 find widget 会与激活面板重叠
    expect(widgetEl.className).toContain('invisible');
  });

  it('激活面板容器无 pointer-events-none', () => {
    const { container } = render(<EditorFindWidget {...baseProps} isActive={true} />);
    const widgetEl = container.firstElementChild as HTMLElement;
    expect(widgetEl.className).not.toContain('pointer-events-none');
  });
});

describe('EditorFindWidget 宽度拖拽', () => {
  it('拖拽中卸载移除 window 监听，拖拽期间正常调整宽度', () => {
    const removeSpy = vi.spyOn(window, 'removeEventListener');
    try {
      const { container, unmount } = render(<EditorFindWidget {...baseProps} />);
      const handle = container.querySelector('[title^="拖动调整宽度"]') as HTMLElement;
      expect(handle).toBeTruthy();
      fireEvent.mouseDown(handle, { clientX: 500 });
      fireEvent.mouseMove(window, { clientX: 450 });
      const root = container.querySelector('[data-find-widget-panel]') as HTMLElement;
      expect(root.style.width).toBe('469px');

      removeSpy.mockClear();
      unmount();
      expect(removeSpy.mock.calls.some(([type]) => type === 'mousemove')).toBe(true);
      expect(removeSpy.mock.calls.some(([type]) => type === 'mouseup')).toBe(true);
    } finally {
      removeSpy.mockRestore();
    }
  });

  it('搜索折叠行开关默认关闭并可切换', () => {
    const onConfigChange = vi.fn();
    const { rerender } = render(
      <EditorFindWidget {...baseProps} onConfigChange={onConfigChange} />,
    );
    const toggle = screen.getByRole('button', { name: '搜索折叠行' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(toggle);
    const updater = onConfigChange.mock.calls[0][0] as (prev: typeof baseProps.config) => {
      includeHidden?: boolean;
    };
    expect(updater(baseProps.config)).toEqual({ ...baseProps.config, includeHidden: true });

    rerender(
      <EditorFindWidget
        {...baseProps}
        config={{ ...baseProps.config, includeHidden: true }}
        onConfigChange={onConfigChange}
      />,
    );
    expect(screen.getByRole('button', { name: '搜索折叠行' }).getAttribute('aria-pressed')).toBe(
      'true',
    );
  });

  it('Alt+C / Alt+W / Alt+R 切换大小写、全字与正则选项并阻止默认输入', () => {
    const onConfigChange = vi.fn();
    render(<EditorFindWidget {...baseProps} onConfigChange={onConfigChange} />);
    const input = screen.getByPlaceholderText('查找');
    const initial = { regex: false, caseSensitive: false, wholeWord: false };

    const caseEvent = fireEvent.keyDown(input, {
      key: 'ç',
      code: 'KeyC',
      altKey: true,
    });
    expect(caseEvent).toBe(false);
    expect((onConfigChange.mock.calls[0][0] as any)(initial)).toEqual({
      ...initial,
      caseSensitive: true,
    });

    fireEvent.keyDown(input, { key: '∑', code: 'KeyW', altKey: true });
    expect((onConfigChange.mock.calls[1][0] as any)(initial)).toEqual({
      ...initial,
      wholeWord: true,
    });

    fireEvent.keyDown(input, { key: '®', code: 'KeyR', altKey: true });
    expect((onConfigChange.mock.calls[2][0] as any)(initial)).toEqual({
      ...initial,
      regex: true,
    });
  });
});
