/**
 * 日志行右键菜单验收测试（视口避让、键盘导航与行操作前提）。
 *
 * 问题：
 * - 菜单以鼠标坐标作为 fixed 定位，靠近视口右/下边缘时会被裁切。
 * - 空白区域/尚未加载的骨架行没有已解析物理行，曾以可视索引兜底触发书签写入。
 *
 * 期望：菜单夹取到视口内；仅对已加载日志行提供行操作。
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

const { readDisplayRowsMock } = vi.hoisted(() => ({
  readDisplayRowsMock: vi.fn(),
}));

vi.mock('../bridge_client', () => ({
  readDisplayRows: readDisplayRowsMock,
}));

const ROW = {
  kind: 'line' as const,
  index: 2,
  content: 'ERROR failure',
  segments: [],
  visualIndex: 0,
  hidden: false,
  fold: undefined,
};

const originalClientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight');
const originalClientWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientWidth');

function mockViewportSize() {
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get: () => 600,
  });
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', {
    configurable: true,
    get: () => 900,
  });
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  readDisplayRowsMock.mockReset();
  if (originalClientHeight) {
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight);
  }
  if (originalClientWidth) {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', originalClientWidth);
  }
});

const baseProps = {
  totalLines: 1,
  fileId: 'f1',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  onAddLayer: vi.fn(),
};

function mockLoadedRow() {
  mockViewportSize();
  readDisplayRowsMock.mockResolvedValue({
    rows: [ROW],
    sessionId: 's1',
    revision: 1,
    layout: { displayLen: 1, hiddenRunCount: 0, expandedRunCount: 0, layoutRevision: 0 },
  });
}

async function waitForRow(): Promise<HTMLElement> {
  return waitFor(() => {
    const row = document.querySelector('.log-row') as HTMLElement | null;
    expect(row).toBeTruthy();
    return row as HTMLElement;
  });
}

describe('LogViewer 右键菜单视口避让', () => {
  it('靠近视口右下角时菜单完整显示在视口内', async () => {
    mockLoadedRow();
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
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 1270, clientY: 570 });

    const menu = document.querySelector('.context-menu-popup') as HTMLElement;
    expect(menu).toBeTruthy();

    await waitFor(() => {
      // 1280 - 160 - 8；577 - 200 - 8
      expect(menu.style.left).toBe('1112px');
      expect(menu.style.top).toBe('369px');
    });
  });

  it('菜单项具备 menuitem 语义并支持方向键导航', async () => {
    mockLoadedRow();
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });

    const items = await screen.findAllByRole('menuitem');
    expect(items.length).toBeGreaterThanOrEqual(3);
    // 打开后聚焦第一项并建立 roving tabIndex（仅当前项为 0）
    await waitFor(() => expect(document.activeElement).toBe(items[0]));
    expect(items.map((item) => item.tabIndex)).toEqual(items.map((_, i) => (i === 0 ? 0 : -1)));

    fireEvent.keyDown(items[0], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[1]);
    expect(items.map((item) => item.tabIndex)).toEqual(items.map((_, i) => (i === 1 ? 0 : -1)));

    fireEvent.keyDown(items[1], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[0]);

    // 首项继续向上应循环到末项
    fireEvent.keyDown(items[0], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[items.length - 1]);
  });

  it('按 Escape 关闭菜单且不触发全局 Escape 行为', async () => {
    mockLoadedRow();
    const { container } = render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });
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
    mockLoadedRow();
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });
    expect(document.querySelector('.context-menu-popup')).toBeTruthy();

    fireEvent.mouseDown(document.body);

    await waitFor(() => {
      expect(document.querySelector('.context-menu-popup')).toBeNull();
    });
  });

  it('正常位置不受影响（不被无故挪动）', async () => {
    mockLoadedRow();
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
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 120, clientY: 100 });

    const menu = document.querySelector('.context-menu-popup') as HTMLElement;
    await waitFor(() => {
      expect(menu.style.left).toBe('120px');
      expect(menu.style.top).toBe('100px');
    });
  });

  it('空白区域无选区时不打开空菜单，也不触发书签操作', async () => {
    mockLoadedRow();
    const onToggleBookmark = vi.fn();
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} onToggleBookmark={onToggleBookmark} />);
    await waitForRow();
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 100, clientY: 100 });

    expect(document.querySelector('.context-menu-popup')).toBeNull();
    expect(onToggleBookmark).not.toHaveBeenCalled();
  });

  it('骨架行尚未解析物理行时不提供行操作，避免把可视索引当物理行写书签', async () => {
    mockViewportSize();
    // 行数据永不返回：渲染骨架行（data-log-index=0，但无物理行号映射）
    readDisplayRowsMock.mockReturnValue(new Promise(() => {}));
    const onToggleBookmark = vi.fn();
    render(
      <LogViewer
        {...baseProps}
        totalLines={10}
        onAddLayer={vi.fn()}
        onToggleBookmark={onToggleBookmark}
      />,
    );
    const skeleton = document.querySelector('.log-row') as HTMLElement;
    expect(skeleton).toBeTruthy();
    expect(skeleton.dataset.logIndex).toBe('0');

    fireEvent.contextMenu(skeleton, { clientX: 100, clientY: 100 });

    expect(document.querySelector('.context-menu-popup')).toBeNull();
    expect(onToggleBookmark).not.toHaveBeenCalled();
  });

  it('空白区域有选区时仅提供选区操作，不显示行操作', async () => {
    mockLoadedRow();
    vi.spyOn(window, 'getSelection').mockReturnValue({
      toString: () => 'ERROR',
    } as unknown as Selection);
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    await waitForRow();
    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    fireEvent.contextMenu(viewer, { clientX: 100, clientY: 100 });

    expect(screen.getByRole('menuitem', { name: '复制选中内容' })).toBeTruthy();
    expect(screen.queryByRole('menuitem', { name: '切换书签' })).toBeNull();
    expect(screen.queryByRole('menuitem', { name: '复制整行' })).toBeNull();
    expect(screen.queryByRole('menuitem', { name: '复制整行（含行号）' })).toBeNull();
  });

  it('过滤视图下右键行操作使用物理行号而非可视索引', async () => {
    mockLoadedRow();
    const onToggleBookmark = vi.fn();
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} onToggleBookmark={onToggleBookmark} />);
    const row = await waitForRow();
    expect(row.dataset.logIndex).toBe('0');
    expect(row.dataset.physicalIndex).toBe('2');
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });
    fireEvent.click(await screen.findByRole('menuitem', { name: '切换书签' }));
    expect(onToggleBookmark).toHaveBeenCalledWith(2);
  });

  it('Escape 关闭菜单后焦点归还打开前的触发元素', async () => {
    mockLoadedRow();
    const { container } = render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    const trigger = document.createElement('button');
    container.appendChild(trigger);
    trigger.focus();
    expect(document.activeElement).toBe(trigger);

    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });
    const items = await screen.findAllByRole('menuitem');
    await waitFor(() => expect(document.activeElement).toBe(items[0]));

    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(document.querySelector('.context-menu-popup')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(trigger));
  });

  it('无预置焦点时右键关闭菜单后聚焦日志视图容器，焦点不丢到 body', async () => {
    mockLoadedRow();
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    expect(document.activeElement).toBe(document.body);

    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });
    await screen.findAllByRole('menuitem');
    fireEvent.keyDown(document, { key: 'Escape' });

    await waitFor(() => {
      expect(document.activeElement).toBe(document.querySelector('[data-logviewer]'));
    });
  });

  it('菜单内 Tab/Shift+Tab 循环聚焦并覆盖高亮色板子项，不逃逸出菜单', async () => {
    mockLoadedRow();
    vi.spyOn(window, 'getSelection').mockReturnValue({
      toString: () => 'ERROR failure',
    } as unknown as Selection);
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });

    const items = await screen.findAllByRole('menuitem');
    await waitFor(() => expect(document.activeElement).toBe(items[0]));

    fireEvent.keyDown(items[0], { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(items[items.length - 1]);
    fireEvent.keyDown(items[items.length - 1], { key: 'Tab' });
    expect(document.activeElement).toBe(items[0]);

    const highlightItem = screen.getByRole('menuitem', { name: /高亮/ });
    highlightItem.focus();
    fireEvent.click(highlightItem);
    const submenu = await screen.findByTestId('highlight-color-submenu');
    const swatch = submenu.querySelector('button') as HTMLButtonElement;
    expect(swatch).toBeTruthy();
    fireEvent.keyDown(highlightItem, { key: 'Tab' });
    expect(document.activeElement).toBe(swatch);
  });

  it('高亮色板子菜单支持 ArrowRight 进入、ArrowLeft/Escape 逐层返回且不误关右键菜单', async () => {
    mockLoadedRow();
    vi.spyOn(window, 'getSelection').mockReturnValue({
      toString: () => 'ERROR failure',
    } as unknown as Selection);
    render(<LogViewer {...baseProps} onAddLayer={vi.fn()} />);
    const row = await waitForRow();
    fireEvent.contextMenu(row, { clientX: 100, clientY: 100 });

    const highlightItem = await screen.findByRole('menuitem', { name: /高亮/ });
    highlightItem.focus();
    fireEvent.keyDown(highlightItem, { key: 'ArrowRight' });
    const submenu = await screen.findByTestId('highlight-color-submenu');
    const swatch = submenu.querySelector('button') as HTMLButtonElement;
    expect(document.activeElement).toBe(swatch);

    // 子菜单内 Escape 仅收起子菜单，焦点回到触发项且右键菜单保留
    let reachedDocument = false;
    const probe = () => {
      reachedDocument = true;
    };
    document.addEventListener('keydown', probe, true);
    fireEvent.keyDown(swatch, { key: 'Escape' });
    document.removeEventListener('keydown', probe, true);
    await waitFor(() => expect(screen.queryByTestId('highlight-color-submenu')).toBeNull());
    expect(document.querySelector('.context-menu-popup')).toBeTruthy();
    expect(document.activeElement).toBe(highlightItem);
    expect(reachedDocument).toBe(false);

    // ArrowLeft 同样收起子菜单并归还焦点
    fireEvent.keyDown(highlightItem, { key: 'ArrowRight' });
    const submenu2 = await screen.findByTestId('highlight-color-submenu');
    const swatch2 = submenu2.querySelector('button') as HTMLButtonElement;
    expect(document.activeElement).toBe(swatch2);
    fireEvent.keyDown(swatch2, { key: 'ArrowLeft' });
    await waitFor(() => expect(screen.queryByTestId('highlight-color-submenu')).toBeNull());
    expect(document.querySelector('.context-menu-popup')).toBeTruthy();
    expect(document.activeElement).toBe(highlightItem);

    // 子菜单已收起时 Escape 关闭整棵右键菜单
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(document.querySelector('.context-menu-popup')).toBeNull());
  });
});
