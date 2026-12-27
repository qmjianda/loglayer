/**
 * 日志行右键菜单视口避让验收测试。
 *
 * 问题：菜单以鼠标坐标作为 fixed 定位，靠近视口右/下边缘时会被裁切，
 * 用户只能看到几像素宽的菜单条，无法操作。
 * 期望：菜单渲染前按实际尺寸夹取到视口内（与 BookmarkPopover 一致）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(async () => null),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const baseProps = {
  totalLines: 1,
  fileId: 'f1',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
};

describe('LogViewer 右键菜单视口避让', () => {
  it('靠近视口右下角时菜单完整显示在视口内', async () => {
    // 菜单实际尺寸 160x200；视口 1280x577，鼠标落点 (1270, 570)
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
      width: 160,
      height: 200,
      top: 0,
      left: 0,
      right: 160,
      bottom: 200,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    } as DOMRect);
    Object.defineProperty(window, 'innerWidth', { value: 1280, configurable: true });
    Object.defineProperty(window, 'innerHeight', { value: 577, configurable: true });

    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 1270, clientY: 570 });

    const menu = document.querySelector('.context-menu-popup') as HTMLElement;
    expect(menu).toBeTruthy();

    await waitFor(() => {
      // 1280 - 160 - 8；577 - 200 - 8
      expect(menu.style.left).toBe('1112px');
      expect(menu.style.top).toBe('369px');
    });
  });

  it('菜单项具备 menuitem 语义并支持方向键导航', async () => {
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 100, clientY: 100 });

    const items = await screen.findAllByRole('menuitem');
    expect(items.length).toBeGreaterThanOrEqual(3);
    // 打开后聚焦第一项
    await waitFor(() => expect(document.activeElement).toBe(items[0]));

    fireEvent.keyDown(items[0], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[1]);

    fireEvent.keyDown(items[1], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[0]);

    // 首项继续向上应循环到末项
    fireEvent.keyDown(items[0], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[items.length - 1]);
  });

  it('按 Escape 关闭菜单且不触发全局 Escape 行为', async () => {
    const { container } = render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 100, clientY: 100 });
    expect(document.querySelector('.context-menu-popup')).toBeTruthy();

    // 捕获阶段拦截：事件不应继续冒泡到 window 的全局 Escape 处理器
    let reachedWindow = false;
    const probe = () => {
      reachedWindow = true;
    };
    window.addEventListener('keydown', probe);
    fireEvent.keyDown(document, { key: 'Escape' });
    window.removeEventListener('keydown', probe);

    await waitFor(() => {
      expect(document.querySelector('.context-menu-popup')).toBeNull();
    });
    expect(reachedWindow).toBe(false);
    expect(container).toBeTruthy();
  });

  it('点击菜单外部时关闭', async () => {
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 100, clientY: 100 });
    expect(document.querySelector('.context-menu-popup')).toBeTruthy();

    fireEvent.mouseDown(document.body);

    await waitFor(() => {
      expect(document.querySelector('.context-menu-popup')).toBeNull();
    });
  });

  it('正常位置不受影响（不被无故挪动）', async () => {
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
      width: 160,
      height: 200,
      top: 0,
      left: 0,
      right: 160,
      bottom: 200,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    } as DOMRect);
    Object.defineProperty(window, 'innerWidth', { value: 1280, configurable: true });
    Object.defineProperty(window, 'innerHeight', { value: 577, configurable: true });

    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 120, clientY: 100 });

    const menu = document.querySelector('.context-menu-popup') as HTMLElement;
    await waitFor(() => {
      expect(menu.style.left).toBe('120px');
      expect(menu.style.top).toBe('100px');
    });
  });
});
