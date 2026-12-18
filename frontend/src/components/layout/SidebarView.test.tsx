/**
 * SidebarView 布局组件验收测试（refactor-app-orchestration 3.1）。
 *
 * 对应 spec: app-orchestration-structure
 * - Requirement 布局 JSX 归属专用组件：布局组件可独立渲染（props 契约接收数据与回调）
 * - Requirement App.tsx 编排层瘦身：行为保持不变（回归由既有 e2e 承担）
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, cleanup, screen, fireEvent } from '@testing-library/react';
import { SidebarView } from './SidebarView';

afterEach(cleanup);

const baseProps = {
  activeView: 'main' as const,
  panelView: 'main' as const,
  setActiveView: vi.fn(),
  sidebarWidth: 288,
  setSidebarWidth: vi.fn(),
  isMobile: false,
  workspaceRoot: null,
  files: [],
  activeFileId: null,
  activeFile: undefined,
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  setSearchConfig: vi.fn(),
  searchQuery: '',
  setSearchQuery: vi.fn(),
  searchMatchCount: 0,
  currentMatchNumber: 0,
  isWatching: false,
  hasNewContent: false,
  onToggleWatch: vi.fn(),
  onOpenSettings: vi.fn(),
  onOpenFileByPath: vi.fn(),
  onOpen: vi.fn(),
  onFileActivate: vi.fn(),
  onFileRemove: vi.fn(),
  onFindNavigate: vi.fn(),
  onJumpToLine: vi.fn(),
  onJumpToRank: vi.fn(async () => -1),
  onWorkspaceResult: vi.fn(),
  recentFiles: [],
  onOpenRecent: vi.fn(),
  onRemoveRecent: vi.fn(),
  onClearRecent: vi.fn(),
};

describe('SidebarView 布局组件（3.1）', () => {
  it('给定 props 可挂载渲染，不抛出异常', () => {
    expect(() => render(<SidebarView {...baseProps} />)).not.toThrow();
  });

  it('无活动文件时仍渲染侧栏按钮列', () => {
    const { container } = render(<SidebarView {...baseProps} />);
    // Sidebar 按钮列存在（flex 布局根节点非空）
    expect(container.firstChild).toBeTruthy();
  });

  it('main 视图渲染侧栏面板容器', () => {
    const { container } = render(<SidebarView {...baseProps} />);
    // 面板容器 div（含 border-r 类）存在
    const panel = container.querySelector('[class*="border-r"]');
    expect(panel).toBeTruthy();
  });

  it('帮助激活时侧栏仍渲染上一视图', () => {
    render(
      <SidebarView
        {...baseProps}
        activeView="help"
        panelView="workspace"
        workspaceRoot={{ path: '/tmp/ws', name: 'ws' }}
      />,
    );
    expect(screen.getByRole('heading', { name: '工作区搜索' })).toBeTruthy();
  });

  it('底部设置按钮具备可访问名称、悬停提示并触发回调', () => {
    const onOpenSettings = vi.fn();
    render(<SidebarView {...baseProps} onOpenSettings={onOpenSettings} />);
    const button = screen.getByRole('button', { name: '设置' });
    expect(button.getAttribute('title')).toBe('设置');

    fireEvent.click(button);
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it('宽度拖拽手柄可键盘调整并具备 separator 语义', () => {
    const setSidebarWidth = vi.fn();
    render(<SidebarView {...baseProps} sidebarWidth={288} setSidebarWidth={setSidebarWidth} />);
    const handle = screen.getByRole('separator', { name: '调整侧栏宽度' });
    expect(handle.getAttribute('tabindex')).toBe('0');
    expect(handle.getAttribute('aria-valuenow')).toBe('288');

    fireEvent.keyDown(handle, { key: 'ArrowRight' });
    expect(setSidebarWidth).toHaveBeenCalledWith(304);
    fireEvent.keyDown(handle, { key: 'ArrowLeft' });
    expect(setSidebarWidth).toHaveBeenCalledWith(272);
  });

  it('键盘调整宽度时按 200-600 夹取', () => {
    const setSidebarWidth = vi.fn();
    const { rerender } = render(
      <SidebarView {...baseProps} sidebarWidth={200} setSidebarWidth={setSidebarWidth} />,
    );
    fireEvent.keyDown(screen.getByRole('separator', { name: '调整侧栏宽度' }), {
      key: 'ArrowLeft',
    });
    expect(setSidebarWidth).toHaveBeenLastCalledWith(200);

    rerender(<SidebarView {...baseProps} sidebarWidth={600} setSidebarWidth={setSidebarWidth} />);
    fireEvent.keyDown(screen.getByRole('separator', { name: '调整侧栏宽度' }), {
      key: 'ArrowRight',
    });
    expect(setSidebarWidth).toHaveBeenLastCalledWith(600);
  });

  it('移动端侧栏绝对定位覆盖内容，不与编辑器争抢宽度', () => {
    const { container } = render(<SidebarView {...baseProps} isMobile />);
    // 面板容器不能同时带 relative：CSS 顺序下 relative 会覆盖 absolute，
    // 导致移动端侧栏参与文档流并挤压编辑器。
    const panel = container.querySelector('[class~="group/sidebar"]') as HTMLElement;
    expect(panel).toBeTruthy();
    expect(panel.className).toContain('absolute');
    expect(panel.className).not.toContain('relative');
  });
});

describe('SidebarView 搜索视图', () => {
  afterEach(cleanup);

  it('渲染搜索视图并透传 pipelineRevision', async () => {
    render(
      <SidebarView
        {...baseProps}
        activeView="search"
        panelView="search"
        activeFileId="f1"
        searchQuery="match"
        searchMatchCount={0}
        pipelineRevision={3}
      />,
    );
    expect(await screen.findByText('无结果')).toBeTruthy();
  });

  it('拖拽调整宽度过程中卸载移除 document 监听，且拖拽期间正常更新宽度', () => {
    const setSidebarWidth = vi.fn();
    const removeSpy = vi.spyOn(document, 'removeEventListener');
    try {
      const { unmount } = render(
        <SidebarView {...baseProps} sidebarWidth={288} setSidebarWidth={setSidebarWidth} />,
      );
      const handle = screen.getByRole('separator', { name: '调整侧栏宽度' });
      fireEvent.mouseDown(handle, { clientX: 288 });
      fireEvent.mouseMove(document, { clientX: 320 });
      expect(setSidebarWidth).toHaveBeenCalledWith(320);

      removeSpy.mockClear();
      unmount();
      expect(removeSpy.mock.calls.some(([type]) => type === 'mousemove')).toBe(true);
      expect(removeSpy.mock.calls.some(([type]) => type === 'mouseup')).toBe(true);
    } finally {
      removeSpy.mockRestore();
    }
  });
});
