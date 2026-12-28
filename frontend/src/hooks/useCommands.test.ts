/**
 * 命令与快捷键验收测试。
 *
 * 追溯 spec: shortcut-discovery / dockview-split（面板命令与快捷键）
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { renderHook } from '@testing-library/react';
import { useCommands } from './useCommands';
import { LayerType } from '../types';
import { addRecentColor, RECOMMENDED_COLORS } from '../constants/colors';

const baseDeps = () => ({
  handleOpenFolder: vi.fn(),
  handleToggleWatch: vi.fn(),
  findNextSearchMatchWithJump: vi.fn(),
  setIsGoToLineVisible: vi.fn(),
  setActiveView: vi.fn(),
  setIsCommandPaletteVisible: vi.fn(),
  setIsSettingsVisible: vi.fn(),
  setIsShortcutsVisible: vi.fn(),
  setIsDebugVisible: vi.fn(),
  addLayer: vi.fn(),
  activeFileId: 'f1',
  activeFile: { id: 'f1', name: 'app.log', path: '/tmp/app.log' } as any,
  bookmarks: {},
  onSplitPanel: vi.fn(),
  onClosePanel: vi.fn(),
  onCopyActiveFilePath: vi.fn(),
  onToggleSidebar: vi.fn(),
  onToggleInspector: vi.fn(),
  onZoomIn: vi.fn(),
  onZoomOut: vi.fn(),
  onResetZoom: vi.fn(),
  onToggleTheme: vi.fn(),
  canReopenClosed: false,
  onReopenClosed: vi.fn(),
  onExportVisible: vi.fn(),
  onCollapseAllHiddenRuns: vi.fn(),
});

const mockSelection = (text: string) => {
  vi.spyOn(window, 'getSelection').mockReturnValue({
    toString: () => text,
  } as unknown as Selection);
};

describe('useCommands - 命令注册', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('注册 layer.highlightSelection 命令（Mod+Shift+H，图层类）', () => {
    const { result } = renderHook(() => useCommands(baseDeps()));
    const cmd = result.current.find((c) => c.id === 'layer.highlightSelection');
    expect(cmd).toBeTruthy();
    expect(cmd?.shortcut).toContain('Shift');
    expect(cmd?.shortcut).toContain('H');
    expect(cmd?.category).toBe('图层');
    expect(cmd?.label).toBeTruthy();
  });

  it('注册分屏、关闭面板与复制路径命令', () => {
    const { result } = renderHook(() => useCommands(baseDeps()));
    const ids = result.current.map((c) => c.id);

    expect(ids).toContain('panel.splitRight');
    expect(ids).toContain('panel.splitDown');
    expect(ids).toContain('panel.close');
    expect(ids).toContain('file.copyPath');
    expect(ids).toContain('file.exportTxt');
    expect(ids).toContain('panel.reopenClosed');
    expect(ids).toContain('view.workspace');
  });

  it('触发命令以选中文本为 query、最近使用色为 color 创建高亮图层', () => {
    addRecentColor('#22c55e');
    mockSelection('ERROR timeout');
    const deps = baseDeps();
    const { result } = renderHook(() => useCommands(deps));

    const cmd = result.current.find((c) => c.id === 'layer.highlightSelection')!;
    cmd.action();

    expect(deps.addLayer).toHaveBeenCalledWith(LayerType.HIGHLIGHT, {
      query: 'ERROR timeout',
      color: '#22c55e',
    });
  });

  it('无最近使用色时用默认推荐色创建', () => {
    mockSelection('WARN');
    const deps = baseDeps();
    const { result } = renderHook(() => useCommands(deps));

    const cmd = result.current.find((c) => c.id === 'layer.highlightSelection')!;
    cmd.action();

    expect(deps.addLayer).toHaveBeenCalledWith(LayerType.HIGHLIGHT, {
      query: 'WARN',
      color: RECOMMENDED_COLORS[0],
    });
  });

  it('无选中文本时不创建图层', () => {
    mockSelection('');
    const deps = baseDeps();
    const { result } = renderHook(() => useCommands(deps));

    const cmd = result.current.find((c) => c.id === 'layer.highlightSelection')!;
    cmd.action();

    expect(deps.addLayer).not.toHaveBeenCalled();
  });

  it('执行分屏、关闭与复制路径命令', () => {
    const deps = baseDeps();
    const { result } = renderHook(() => useCommands(deps));

    result.current.find((c) => c.id === 'panel.splitRight')!.action();
    result.current.find((c) => c.id === 'panel.splitDown')!.action();
    result.current.find((c) => c.id === 'panel.close')!.action();
    result.current.find((c) => c.id === 'file.copyPath')!.action();

    expect(deps.onSplitPanel).toHaveBeenNthCalledWith(1, 'right');
    expect(deps.onSplitPanel).toHaveBeenNthCalledWith(2, 'below');
    expect(deps.onClosePanel).toHaveBeenCalled();
    expect(deps.onCopyActiveFilePath).toHaveBeenCalled();
  });

  it('执行导出与重开关闭标签命令', () => {
    const deps = baseDeps();
    deps.canReopenClosed = true;
    const { result } = renderHook(() => useCommands(deps));

    result.current.find((c) => c.id === 'file.exportJson')!.action();
    result.current.find((c) => c.id === 'panel.reopenClosed')!.action();

    expect(deps.onExportVisible).toHaveBeenCalledWith('json');
    expect(deps.onReopenClosed).toHaveBeenCalled();
  });

  it('无关闭历史时快捷键不触发重开', () => {
    const deps = baseDeps();
    deps.canReopenClosed = false;
    renderHook(() => useCommands(deps));
    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 't',
        ctrlKey: true,
        altKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onReopenClosed).not.toHaveBeenCalled();
  });
});

describe('useCommands - 快捷键监听', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('Ctrl+Shift+H 触发高亮选中文本', () => {
    addRecentColor('#a855f7');
    mockSelection('DB timeout');
    const deps = baseDeps();
    renderHook(() => useCommands(deps));

    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'h', ctrlKey: true, shiftKey: true, bubbles: true }),
    );

    expect(deps.addLayer).toHaveBeenCalledWith(LayerType.HIGHLIGHT, {
      query: 'DB timeout',
      color: '#a855f7',
    });
  });

  it('F1 打开命令面板，? 打开快捷键面板', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }));
    expect(deps.setIsCommandPaletteVisible).toHaveBeenCalledWith(true);

    window.dispatchEvent(new KeyboardEvent('keydown', { key: '?', shiftKey: true, bubbles: true }));
    expect(deps.setIsShortcutsVisible).toHaveBeenCalledWith(true);
  });

  it('Ctrl+\\ 向右分屏，Ctrl+Shift+\\ 向下分屏', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));

    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: '\\',
        code: 'Backslash',
        ctrlKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onSplitPanel).toHaveBeenCalledWith('right');

    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: '|',
        code: 'Backslash',
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onSplitPanel).toHaveBeenCalledWith('below');
  });

  it('Alt+W 关闭当前面板，Ctrl+J 切换检视面板', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', altKey: true, bubbles: true }));
    expect(deps.onClosePanel).toHaveBeenCalled();

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'j', ctrlKey: true, bubbles: true }));
    expect(deps.onToggleInspector).toHaveBeenCalled();
  });

  it('Ctrl+Shift+F 打开工作区搜索，Ctrl+Alt+T 重开关闭标签', () => {
    const deps = baseDeps();
    deps.canReopenClosed = true;
    renderHook(() => useCommands(deps));

    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 'F',
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
      }),
    );
    expect(deps.setActiveView).toHaveBeenCalledWith('workspace');

    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 't',
        ctrlKey: true,
        altKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onReopenClosed).toHaveBeenCalled();
  });

  it('无关闭历史时快捷键不触发重开', () => {
    const deps = baseDeps();
    deps.canReopenClosed = false;
    renderHook(() => useCommands(deps));
    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 't',
        ctrlKey: true,
        altKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onReopenClosed).not.toHaveBeenCalled();
  });

  it('全部折叠隐藏段命令与 Mod+Alt+[ 快捷键（输入框让位）', () => {
    const deps = baseDeps();
    deps.activeFile = {
      ...deps.activeFile,
      hiddenRunCount: 2,
      expandedRunCount: 1,
    } as typeof deps.activeFile;
    const { result } = renderHook(() => useCommands(deps));
    const cmd = result.current.find((c) => c.id === 'view.collapseAll');
    expect(cmd).toBeTruthy();
    expect(cmd?.label).toBe('全部折叠隐藏段');
    expect(cmd?.enabled).toBe(true);
    expect(cmd?.shortcut).toContain('Alt');
    cmd?.action();
    expect(deps.onCollapseAllHiddenRuns).toHaveBeenCalledTimes(1);

    deps.onCollapseAllHiddenRuns.mockClear();
    window.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: '{',
        code: 'BracketLeft',
        ctrlKey: true,
        altKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onCollapseAllHiddenRuns).toHaveBeenCalledTimes(1);

    deps.onCollapseAllHiddenRuns.mockClear();
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    input.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: '[',
        code: 'BracketLeft',
        ctrlKey: true,
        altKey: true,
        bubbles: true,
      }),
    );
    expect(deps.onCollapseAllHiddenRuns).not.toHaveBeenCalled();
    input.remove();

    // 无展开段时命令禁用
    deps.activeFile = { ...deps.activeFile, expandedRunCount: 0 } as typeof deps.activeFile;
    const disabledRender = renderHook(() => useCommands(deps));
    expect(disabledRender.result.current.find((c) => c.id === 'view.collapseAll')?.enabled).toBe(
      false,
    );
  });

  it('F3 / Shift+F3 经全局导航回调定位下一个/上一个匹配（输入框内也生效）', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F3', bubbles: true }));
    expect(deps.findNextSearchMatchWithJump).toHaveBeenLastCalledWith('next');
    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'F3', shiftKey: true, bubbles: true }),
    );
    expect(deps.findNextSearchMatchWithJump).toHaveBeenLastCalledWith('prev');

    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'F3', bubbles: true }));
    expect(deps.findNextSearchMatchWithJump).toHaveBeenLastCalledWith('next');
    input.remove();
  });

  it('Ctrl+= / Ctrl+- / Ctrl+0 调整字体', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));

    window.dispatchEvent(new KeyboardEvent('keydown', { key: '=', ctrlKey: true, bubbles: true }));
    expect(deps.onZoomIn).toHaveBeenCalled();

    window.dispatchEvent(new KeyboardEvent('keydown', { key: '-', ctrlKey: true, bubbles: true }));
    expect(deps.onZoomOut).toHaveBeenCalled();

    window.dispatchEvent(new KeyboardEvent('keydown', { key: '0', ctrlKey: true, bubbles: true }));
    expect(deps.onResetZoom).toHaveBeenCalled();
  });

  it('输入框聚焦时不触发问号快捷键', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();

    input.dispatchEvent(new KeyboardEvent('keydown', { key: '?', shiftKey: true, bubbles: true }));

    expect(deps.setIsShortcutsVisible).not.toHaveBeenCalled();
    input.remove();
  });
  it('输入框聚焦时 Mod+Shift+P/F1 仍打开命令面板', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    input.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 'P',
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
      }),
    );
    expect(deps.setIsCommandPaletteVisible).toHaveBeenCalledWith(true);
    deps.setIsCommandPaletteVisible.mockClear();
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'F1', bubbles: true }));
    expect(deps.setIsCommandPaletteVisible).toHaveBeenCalledWith(true);
    input.remove();
  });

  it('输入框内问号按普通字符处理', () => {
    const deps = baseDeps();
    renderHook(() => useCommands(deps));
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    input.dispatchEvent(new KeyboardEvent('keydown', { key: '?', bubbles: true }));
    expect(deps.setIsShortcutsVisible).not.toHaveBeenCalled();
    input.remove();
  });
});
