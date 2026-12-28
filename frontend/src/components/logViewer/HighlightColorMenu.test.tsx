/**
 * 右键高亮色板子菜单验收测试（layer-interaction-redesign 阶段 2）
 *
 * 追溯 spec: layer-interaction → "右键创建带色高亮"
 * - 子菜单含推荐色与最近使用色，最近使用色置顶
 * - 点选颜色即回调 onPick(color)，一步创建带色高亮
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { cleanup, render, screen, fireEvent, within } from '@testing-library/react';
import { HighlightColorMenu } from './HighlightColorMenu';
import { RECOMMENDED_COLORS, addRecentColor, getRecentColors } from '../../constants/colors';

describe('HighlightColorMenu 右键色板子菜单（右键创建带色高亮）', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('hover 按钮后展开推荐色板（16 色）', () => {
    render(<HighlightColorMenu onPick={vi.fn()} />);

    // 初始只显示主按钮
    expect(screen.getByRole('button', { name: /高亮/ })).toBeTruthy();
    expect(screen.queryByTitle(RECOMMENDED_COLORS[0])).toBeNull();

    fireEvent.mouseEnter(screen.getByRole('button', { name: /高亮/ }));
    RECOMMENDED_COLORS.forEach((c) => {
      expect(screen.getByTitle(c)).toBeTruthy();
    });
  });

  it('点选颜色回调 onPick 并带上该颜色', () => {
    const onPick = vi.fn();
    render(<HighlightColorMenu onPick={onPick} />);
    fireEvent.mouseEnter(screen.getByRole('button', { name: /高亮/ }));

    const target = RECOMMENDED_COLORS[5];
    fireEvent.click(screen.getByTitle(target));
    expect(onPick).toHaveBeenCalledWith(target);
  });

  it('最近使用色显示在色板区（未 hover 前按钮不出现）', () => {
    addRecentColor('#123456');
    render(<HighlightColorMenu onPick={vi.fn()} />);
    fireEvent.mouseEnter(screen.getByRole('button', { name: /高亮/ }));

    expect(screen.getByTitle('#123456')).toBeTruthy();
  });

  it('点选颜色后记录为最近使用色', () => {
    const onPick = vi.fn();
    render(<HighlightColorMenu onPick={onPick} />);
    fireEvent.mouseEnter(screen.getByRole('button', { name: /高亮/ }));
    fireEvent.click(screen.getByTitle(RECOMMENDED_COLORS[2]));

    expect(getRecentColors()).toContain(RECOMMENDED_COLORS[2]);
  });

  it('色板子菜单声明 menu/menuitem 语义供方向键导航', () => {
    render(<HighlightColorMenu asMenuItem onPick={vi.fn()} />);
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: /高亮/ }));

    const submenu = screen.getByRole('menu', { name: '高亮颜色' });
    expect(submenu).toBeTruthy();
    expect(screen.getAllByRole('menuitem')).toHaveLength(RECOMMENDED_COLORS.length + 1);
  });

  it('右侧空间不足时向左展开色板，避免溢出视口', () => {
    // 按钮右边缘距视口仅 80px，不足以容纳 132px 宽的色板
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue({
      width: 120,
      height: 24,
      top: 76,
      left: 1080,
      right: 1200,
      bottom: 100,
      x: 1080,
      y: 76,
      toJSON: () => ({}),
    } as DOMRect);
    Object.defineProperty(window, 'innerWidth', { value: 1280, configurable: true });

    render(<HighlightColorMenu onPick={vi.fn()} />);
    fireEvent.mouseEnter(screen.getByRole('button', { name: /高亮/ }));

    const submenu = screen.getByTestId('highlight-color-submenu');
    expect(submenu.className).toContain('right-full');
  });

  it('ArrowRight 展开子菜单并聚焦首个色块，ArrowLeft 收起并归还触发项焦点', () => {
    render(<HighlightColorMenu asMenuItem onPick={vi.fn()} />);
    const trigger = screen.getByRole('menuitem', { name: /高亮/ });
    trigger.focus();
    fireEvent.keyDown(trigger, { key: 'ArrowRight' });

    const submenu = screen.getByRole('menu', { name: '高亮颜色' });
    const swatches = within(submenu).getAllByRole('menuitem');
    expect(document.activeElement).toBe(swatches[0]);
    expect(trigger.getAttribute('aria-expanded')).toBe('true');

    fireEvent.keyDown(swatches[0], { key: 'ArrowLeft' });
    expect(screen.queryByRole('menu', { name: '高亮颜色' })).toBeNull();
    expect(trigger.getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(trigger);
  });

  it.each(['Enter', ' '])('触发项按 %s 展开子菜单并聚焦首个色块', (key) => {
    render(<HighlightColorMenu asMenuItem onPick={vi.fn()} />);
    const trigger = screen.getByRole('menuitem', { name: /高亮/ });
    trigger.focus();
    fireEvent.keyDown(trigger, { key });

    const submenu = screen.getByRole('menu', { name: '高亮颜色' });
    expect(document.activeElement).toBe(within(submenu).getAllByRole('menuitem')[0]);
  });

  it('子菜单聚焦时 Escape 仅收起子菜单并归还触发项焦点', () => {
    render(<HighlightColorMenu asMenuItem onPick={vi.fn()} />);
    const trigger = screen.getByRole('menuitem', { name: /高亮/ });
    trigger.focus();
    fireEvent.keyDown(trigger, { key: 'ArrowRight' });
    const submenu = screen.getByRole('menu', { name: '高亮颜色' });
    const first = within(submenu).getAllByRole('menuitem')[0];
    expect(document.activeElement).toBe(first);

    fireEvent.keyDown(first, { key: 'Escape' });
    expect(screen.queryByRole('menu', { name: '高亮颜色' })).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });
});
