/**
 * useUIState 快捷键冲突回归测试（layer-interaction-redesign 反馈 #6）
 *
 * 追溯 spec: layer-interaction → "快捷键高亮选中文本"
 * - Ctrl+H 触发搜索历史（原有）
 * - Ctrl+Shift+H 不触发搜索历史（让位给"高亮选中文本"，由 useCommands 处理）
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useUIState } from './useUIState';

const baseProps = () => ({
  undo: vi.fn(),
  redo: vi.fn(),
  setSearchQuery: vi.fn(),
  searchQuery: '',
  canvasSelectedText: '',
  onToggleSidebar: vi.fn(),
  onOpenFile: vi.fn(),
  onOpenFolder: vi.fn(),
  onShowSearchHistory: vi.fn(),
});

const fireKey = (key: string, opts: { ctrl?: boolean; shift?: boolean } = {}) => {
  act(() => {
    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key,
        ctrlKey: !!opts.ctrl,
        shiftKey: !!opts.shift,
        bubbles: true,
      }),
    );
  });
};

describe('useUIState 快捷键（快捷键高亮选中文本）', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('Ctrl+H 触发搜索历史', () => {
    const props = baseProps();
    renderHook(() => useUIState(props));
    fireKey('h', { ctrl: true });
    expect(props.onShowSearchHistory).toHaveBeenCalledTimes(1);
  });

  it('Ctrl+Shift+H 不触发搜索历史（让位给高亮选中文本）', () => {
    const props = baseProps();
    renderHook(() => useUIState(props));
    fireKey('h', { ctrl: true, shift: true });
    expect(props.onShowSearchHistory).not.toHaveBeenCalled();
  });

  it('打开帮助时保留上一次侧栏视图', () => {
    const { result } = renderHook(() => useUIState(baseProps()));
    act(() => result.current.setActiveView('workspace'));
    expect(result.current.sidebarView).toBe('workspace');

    act(() => result.current.setActiveView('help'));
    expect(result.current.sidebarView).toBe('workspace');

    act(() => result.current.setActiveView('search'));
    expect(result.current.sidebarView).toBe('search');
  });
});

describe('useUIState 输入态快捷键让位', () => {
  const fireOnInput = (
    key: string,
    opts: { ctrl?: boolean; shift?: boolean; alt?: boolean } = {},
  ) => {
    const input = document.createElement('input');
    document.body.appendChild(input);
    const event = new KeyboardEvent('keydown', {
      key,
      ctrlKey: !!opts.ctrl,
      shiftKey: !!opts.shift,
      altKey: !!opts.alt,
      bubbles: true,
      cancelable: true,
    });
    act(() => {
      input.dispatchEvent(event);
    });
    input.remove();
    return event;
  };

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('输入框内 Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y 不触发图层撤销重做且不 preventDefault', () => {
    const props = baseProps();
    renderHook(() => useUIState(props));

    const undoEvent = fireOnInput('z', { ctrl: true });
    const redoShiftEvent = fireOnInput('z', { ctrl: true, shift: true });
    const redoYEvent = fireOnInput('y', { ctrl: true });

    expect(props.undo).not.toHaveBeenCalled();
    expect(props.redo).not.toHaveBeenCalled();
    expect(undoEvent.defaultPrevented).toBe(false);
    expect(redoShiftEvent.defaultPrevented).toBe(false);
    expect(redoYEvent.defaultPrevented).toBe(false);
  });

  it('输入框内 Ctrl+G 不打开跳转行，F2 不触发书签导航', () => {
    const props = {
      ...baseProps(),
      onNavigateToNextBookmark: vi.fn(),
      onNavigateToPrevBookmark: vi.fn(),
    };
    const { result } = renderHook(() => useUIState(props));

    fireOnInput('g', { ctrl: true });
    expect(result.current.isGoToLineVisible).toBe(false);

    fireOnInput('F2');
    fireOnInput('F2', { shift: true });
    expect(props.onNavigateToNextBookmark).not.toHaveBeenCalled();
    expect(props.onNavigateToPrevBookmark).not.toHaveBeenCalled();
  });

  it('非输入态 Ctrl+Z 与 Ctrl+G 仍正常工作', () => {
    const props = baseProps();
    const { result } = renderHook(() => useUIState(props));

    fireKey('z', { ctrl: true });
    expect(props.undo).toHaveBeenCalledTimes(1);

    fireKey('g', { ctrl: true });
    expect(result.current.isGoToLineVisible).toBe(true);
  });
});

describe('useUIState 全局 Escape 已消费事件守卫', () => {
  it('已被 preventDefault 的 Escape 不再执行全局清空搜索', () => {
    const onClearSearch = vi.fn();
    renderHook(() => useUIState({ ...baseProps(), searchQuery: 'ERROR', onClearSearch }));
    const event = new KeyboardEvent('keydown', {
      key: 'Escape',
      bubbles: true,
      cancelable: true,
    });
    event.preventDefault();
    act(() => {
      window.dispatchEvent(event);
    });
    expect(onClearSearch).not.toHaveBeenCalled();
  });
});

describe('useUIState 跳转滚动重置定时器清理', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('handleJumpToLine 同时记录显示行索引与物理行号', () => {
    const { result } = renderHook(() => useUIState(baseProps()));
    act(() => {
      result.current.handleJumpToLine(4, 10, 17776);
    });
    expect(result.current.scrollToIndex).toBe(4);
    expect(result.current.highlightedIndex).toBe(4);
    expect(result.current.highlightedPhysical).toBe(17776);
  });

  it('跳转后组件卸载时清理未触发的滚动重置定时器', () => {
    vi.useFakeTimers();
    const { result, unmount } = renderHook(() => useUIState(baseProps()));
    act(() => {
      result.current.handleJumpToLine(3, 10);
    });
    expect(vi.getTimerCount()).toBe(1);

    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('定时器仍会在 150ms 后清除滚动信号', () => {
    vi.useFakeTimers();
    const { result } = renderHook(() => useUIState(baseProps()));
    act(() => {
      result.current.handleJumpToLine(3, 10);
    });
    expect(result.current.scrollToIndex).toBe(3);
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(result.current.scrollToIndex).toBeNull();
  });
});
