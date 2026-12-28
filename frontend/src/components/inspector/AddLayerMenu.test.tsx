import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { AddLayerMenu } from './AddLayerMenu';
import type { LayerPreset, LayerRegistryEntry } from '../../types';

const registry: Record<string, LayerRegistryEntry> = {
  HIGHLIGHT: {
    type: 'HIGHLIGHT',
    display_name: '高亮',
    description: '对匹配文本进行着色',
    icon: 'highlight',
    is_builtin: true,
    ui_schema: [],
  },
  BOOKMARK: {
    type: 'BOOKMARK',
    display_name: '书签图层',
    description: '为特定行添加书签标记',
    icon: 'bookmark',
    is_builtin: true,
    is_system_managed: true,
    ui_schema: [],
  },
  'acme:filter': {
    type: 'acme:filter',
    display_name: '插件过滤',
    description: '',
    icon: 'filter',
    is_builtin: false,
    ui_schema: [],
  },
};

const preset: LayerPreset = {
  id: 'p1',
  name: '我的预设',
  layers: [],
};

function props(overrides: Record<string, unknown> = {}) {
  return {
    anchorRect: { top: 100, bottom: 120, right: 200 },
    registry,
    presets: [preset],
    onAddLayer: vi.fn(),
    onApplyPreset: vi.fn(),
    onDeletePreset: vi.fn(),
    onClose: vi.fn(),
    ...overrides,
  };
}

describe('AddLayerMenu', () => {
  it('按内置/插件/预设分组渲染', () => {
    render(<AddLayerMenu {...props()} />);

    expect(screen.getByText('核心图层')).toBeTruthy();
    expect(screen.getByText('高亮')).toBeTruthy();
    expect(screen.getByText('扩展插件')).toBeTruthy();
    expect(screen.getByText('插件过滤')).toBeTruthy();
    expect(screen.getByText('预设')).toBeTruthy();
    expect(screen.getByText('我的预设')).toBeTruthy();
  });

  it('隐藏系统托管图层并用 title 展示图层描述', () => {
    render(<AddLayerMenu {...props()} />);

    expect(screen.queryByText('书签图层')).toBeNull();
    const button = screen.getByText('高亮').closest('button');
    expect(button?.getAttribute('title')).toBe('对匹配文本进行着色');
  });

  it('选择内置图层后回调并关闭', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    fireEvent.click(screen.getByText('高亮'));

    expect(p.onAddLayer).toHaveBeenCalledWith('HIGHLIGHT');
    expect(p.onClose).toHaveBeenCalled();
  });

  it('应用/删除预设', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    fireEvent.click(screen.getByText('我的预设'));
    expect(p.onApplyPreset).toHaveBeenCalledWith(preset);
    expect(p.onClose).toHaveBeenCalled();

    fireEvent.click(screen.getByTitle('删除预设'));
    expect(p.onDeletePreset).toHaveBeenCalledWith('p1');
  });

  it('菜单项通过 click 激活（支持键盘 Enter/Space 合成的 click）且按钮非 submit', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    const item = screen.getByText('高亮').closest('button') as HTMLButtonElement;
    expect(item.type).toBe('button');
    fireEvent.click(item);
    expect(p.onAddLayer).toHaveBeenCalledWith('HIGHLIGHT');
    expect(p.onClose).toHaveBeenCalled();
  });

  it('打开后聚焦首个菜单项，Escape 关闭并阻止冒泡', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    return waitFor(() => {
      expect(document.activeElement).toBe(screen.getByText('高亮').closest('button'));
      const event = new KeyboardEvent('keydown', {
        key: 'Escape',
        bubbles: true,
        cancelable: true,
      });
      window.dispatchEvent(event);
      expect(p.onClose).toHaveBeenCalled();
      expect(event.defaultPrevented).toBe(true);
    });
  });

  it('关闭卸载后焦点归还触发元素，Tab 在菜单内循环', async () => {
    const trigger = document.createElement('button');
    document.body.appendChild(trigger);
    trigger.focus();
    try {
      const p = props();
      const { unmount } = render(<AddLayerMenu {...p} />);
      await waitFor(() => {
        expect(document.activeElement).toBe(screen.getByText('高亮').closest('button'));
      });

      const menu = screen.getByText('核心图层').parentElement as HTMLElement;
      const buttons = Array.from(menu.querySelectorAll('button')) as HTMLButtonElement[];
      buttons[buttons.length - 1].focus();
      fireEvent.keyDown(buttons[buttons.length - 1], { key: 'Tab' });
      expect(document.activeElement).toBe(buttons[0]);
      fireEvent.keyDown(buttons[0], { key: 'Tab', shiftKey: true });
      expect(document.activeElement).toBe(buttons[buttons.length - 1]);

      unmount();
      expect(document.activeElement).toBe(trigger);
    } finally {
      trigger.remove();
    }
  });

  it('删除预设按钮具备可访问名称且键盘聚焦可见', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    const remove = screen.getByRole('menuitem', { name: '删除预设' });
    expect(remove.className).toContain('focus-visible:opacity-100');
    fireEvent.click(remove);
    expect(p.onDeletePreset).toHaveBeenCalledWith('p1');
  });

  it('点击外部关闭', () => {
    const p = props();
    render(<AddLayerMenu {...p} />);

    fireEvent.mouseDown(document.body);

    expect(p.onClose).toHaveBeenCalled();
  });

  it('具备菜单与菜单项 ARIA 语义（分组标题不误作菜单项）', () => {
    render(<AddLayerMenu {...props()} />);

    const menu = screen.getByRole('menu', { name: '添加图层' });
    expect(menu).toBeTruthy();
    const items = screen.getAllByRole('menuitem');
    expect(
      items.map((item) => item.getAttribute('aria-label') ?? item.textContent?.trim()),
    ).toEqual(['高亮', '插件过滤', '我的预设', '删除预设']);
    expect(screen.queryByRole('button', { name: '删除预设' })).toBeNull();
  });

  it('方向键/Home/End 在菜单项间 roving 聚焦并同步 tabIndex', async () => {
    render(<AddLayerMenu {...props()} />);
    const items = screen.getAllByRole('menuitem') as HTMLButtonElement[];
    await waitFor(() => expect(document.activeElement).toBe(items[0]));

    expect(items.map((item) => item.tabIndex)).toEqual([0, -1, -1, -1]);

    fireEvent.keyDown(items[0], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[1]);
    expect(items.map((item) => item.tabIndex)).toEqual([-1, 0, -1, -1]);

    fireEvent.keyDown(items[1], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[0]);
    fireEvent.keyDown(items[0], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(items[3]);
    fireEvent.keyDown(items[3], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[0]);
    fireEvent.keyDown(items[0], { key: 'End' });
    expect(document.activeElement).toBe(items[3]);
    expect(items.map((item) => item.tabIndex)).toEqual([-1, -1, -1, 0]);
    fireEvent.keyDown(items[3], { key: 'Home' });
    expect(document.activeElement).toBe(items[0]);
    expect(items.map((item) => item.tabIndex)).toEqual([0, -1, -1, -1]);

    items[2].focus();
    await waitFor(() => expect(items.map((item) => item.tabIndex)).toEqual([-1, -1, 0, -1]));
  });
});
