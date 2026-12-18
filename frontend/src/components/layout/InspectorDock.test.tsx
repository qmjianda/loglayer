/**
 * InspectorDock 移动端布局回归测试。
 *
 * 与侧栏相同的类冲突：同时出现 relative + absolute 时 CSS 顺序导致 relative 生效，
 * 移动端检视台会参与文档流并挤压编辑器。移动端必须只保留 absolute。
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { InspectorDock, type InspectorDockProps } from './InspectorDock';

// 避免 useLayerRegistry 拉取 bridge_client 并在 jsdom 中建立 WebSocket（undici 事件类型不兼容）
vi.mock('../../hooks/useLayerRegistry', () => ({
  useLayerRegistry: () => ({ registry: {}, loading: false, refresh: vi.fn() }),
}));

afterEach(cleanup);

const baseProps: InspectorDockProps = {
  activeFile: undefined,
  layers: [],
  selectedLayerId: null,
  setSelectedLayerId: vi.fn(),
  layerStats: {},
  inspectorWidth: 280,
  setInspectorWidth: vi.fn(),
  isMobile: false,
  bookmarks: {},
  bookmarkPreviews: {},
  presets: [],
  canUndo: false,
  canRedo: false,
  saveStatus: 'idle',
  onLayerRemove: vi.fn(),
  onLayerToggle: vi.fn(),
  onLayerUpdate: vi.fn(),
  onLayerDrop: vi.fn(),
  onAddLayer: vi.fn(),
  onJumpToLine: vi.fn(),
  onUndo: vi.fn(),
  onRedo: vi.fn(),
  onPresetApply: vi.fn(),
  onPresetDelete: vi.fn(),
  onSavePresetWithName: vi.fn(),
  onToggleBookmark: vi.fn(),
  onClearBookmarks: vi.fn(),
  onJumpToBookmark: vi.fn(),
};

function getDock(container: HTMLElement): HTMLElement {
  const dock = container.querySelector('[class~="group/inspector"]') as HTMLElement | null;
  expect(dock).toBeTruthy();
  return dock as HTMLElement;
}

describe('InspectorDock 响应式定位', () => {
  it('移动端绝对定位覆盖内容，不与编辑器争抢宽度', () => {
    const { container } = render(<InspectorDock {...baseProps} isMobile />);
    const dock = getDock(container);
    expect(dock.className).toContain('absolute');
    expect(dock.className).not.toContain('relative');
  });

  it('宽度拖拽手柄可键盘调整并具备 separator 语义', () => {
    const setInspectorWidth = vi.fn();
    render(
      <InspectorDock {...baseProps} inspectorWidth={300} setInspectorWidth={setInspectorWidth} />,
    );
    const handle = screen.getByRole('separator', { name: '调整检视台宽度' });
    expect(handle.getAttribute('tabindex')).toBe('0');
    expect(handle.getAttribute('aria-valuenow')).toBe('300');

    // 手柄在左边缘：向左拖（ArrowLeft）变宽，向右拖变窄
    fireEvent.keyDown(handle, { key: 'ArrowLeft' });
    expect(setInspectorWidth).toHaveBeenCalledWith(316);
    fireEvent.keyDown(handle, { key: 'ArrowRight' });
    expect(setInspectorWidth).toHaveBeenCalledWith(284);
  });

  it('桌面端保持文档流内相对定位', () => {
    const { container } = render(<InspectorDock {...baseProps} />);
    const dock = getDock(container);
    expect(dock.className).toContain('relative');
    expect(dock.className).not.toContain('absolute');
  });

  it('拖拽调整宽度过程中卸载移除 document 监听，且拖拽期间正常更新宽度', () => {
    const setInspectorWidth = vi.fn();
    const removeSpy = vi.spyOn(document, 'removeEventListener');
    try {
      const { unmount } = render(
        <InspectorDock {...baseProps} inspectorWidth={300} setInspectorWidth={setInspectorWidth} />,
      );
      const handle = screen.getByRole('separator', { name: '调整检视台宽度' });
      fireEvent.mouseDown(handle, { clientX: 300 });
      fireEvent.mouseMove(document, { clientX: 250 });
      expect(setInspectorWidth).toHaveBeenCalledWith(350);

      removeSpy.mockClear();
      unmount();
      expect(removeSpy.mock.calls.some(([type]) => type === 'mousemove')).toBe(true);
      expect(removeSpy.mock.calls.some(([type]) => type === 'mouseup')).toBe(true);
    } finally {
      removeSpy.mockRestore();
    }
  });
});
