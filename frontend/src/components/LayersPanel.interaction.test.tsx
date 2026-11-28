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

function renderPanel() {
  const onSelect = vi.fn();
  const onUpdate = vi.fn();
  render(
    <LayersPanel
      layers={[layer]}
      stats={{}}
      selectedId={null}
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
