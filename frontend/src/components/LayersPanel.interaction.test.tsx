import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { LayersPanel } from './LayersPanel';
import { LayerType } from '../types';
import type { LogLayer } from '../types';

vi.mock('../hooks/useLayerRegistry', () => ({
  useLayerRegistry: () => ({ registry: {}, loading: false, refresh: vi.fn() }),
}));

const layer: LogLayer = {
  id: 'l1',
  name: '高亮层',
  type: LayerType.HIGHLIGHT,
  enabled: true,
  isCollapsed: false,
  config: { query: 'ERROR', color: '#ef4444' },
};

function renderPanel(selectedId: string | null = null) {
  const onSelect = vi.fn();
  const onUpdate = vi.fn();
  render(
    <LayersPanel
      layers={[layer]}
      stats={{}}
      selectedId={selectedId}
      onSelect={onSelect}
      onUpdate={onUpdate}
      onRemove={vi.fn()}
      onToggle={vi.fn()}
      onDrop={vi.fn()}
    />,
  );
  return { onSelect, onUpdate };
}

describe('LayersPanel 键盘与可访问性', () => {
  it('Enter/Space 选中图层，F2 重命名', () => {
    const { onSelect, onUpdate } = renderPanel();
    const row = screen.getByTestId('layer-row-l1');
    expect(row.getAttribute('role')).toBe('treeitem');
    expect(row.getAttribute('aria-selected')).toBe('false');

    fireEvent.keyDown(row, { key: 'Enter' });
    expect(onSelect).toHaveBeenCalledWith('l1');

    fireEvent.keyDown(row, { key: 'F2' });
    const input = screen.getByDisplayValue('高亮层');
    fireEvent.change(input, { target: { value: '新名字' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onUpdate).toHaveBeenCalledWith('l1', { name: '新名字' });
  });

  it('行内操作按钮有可访问名称', () => {
    renderPanel();
    expect(screen.getByRole('button', { name: '重命名' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '禁用' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '删除' })).toBeTruthy();
  });
});

describe('LayersPanel 选中语义', () => {
  it('再次点击已选中图层保持选中，不取消选中', () => {
    const { onSelect } = renderPanel('l1');
    const row = screen.getByTestId('layer-row-l1');
    fireEvent.click(row.firstElementChild as HTMLElement);
    expect(onSelect).not.toHaveBeenCalled();
  });

  it('已选中图层按 Enter 保持选中', () => {
    const { onSelect } = renderPanel('l1');
    fireEvent.keyDown(screen.getByTestId('layer-row-l1'), { key: 'Enter' });
    expect(onSelect).not.toHaveBeenCalled();
  });

  it('点击图层列表空白区域取消选中', () => {
    const { onSelect } = renderPanel('l1');
    fireEvent.click(screen.getByRole('tree', { name: '图层列表' }));
    expect(onSelect).toHaveBeenCalledWith(null);
  });
});
