import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { FilterBar } from './FilterBar';
import { LayerType, type LogLayer, type SearchConfig } from '../types';

afterEach(cleanup);

const filterLayer: LogLayer = {
  id: 'f1',
  name: '过滤图层',
  type: LayerType.FILTER,
  enabled: true,
  config: { query: 'ERROR' },
};

const highlightLayer: LogLayer = {
  id: 'h1',
  name: '高亮图层',
  type: LayerType.HIGHLIGHT,
  enabled: true,
  config: { query: 'WARN' },
};

const config: SearchConfig = { regex: false, caseSensitive: false, mode: 'highlight' };

describe('FilterBar', () => {
  it('无过滤条件时渲染固定高度空态', () => {
    render(
      <FilterBar
        layers={[highlightLayer]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );
    const bar = screen.getByTestId('filter-bar');
    expect(bar.getAttribute('data-empty')).toBe('true');
    expect(screen.getByText('无过滤条件')).toBeTruthy();
  });

  it('展示搜索过滤和图层，并支持移除/选中', () => {
    const onSelectLayer = vi.fn();
    const onRemoveLayer = vi.fn();
    const onClearSearchFilter = vi.fn();
    render(
      <FilterBar
        layers={[filterLayer, highlightLayer]}
        searchQuery="timeout"
        searchConfig={{ ...config, mode: 'filter' }}
        onSelectLayer={onSelectLayer}
        onRemoveLayer={onRemoveLayer}
        onClearSearchFilter={onClearSearchFilter}
      />,
    );

    expect(screen.getByText('搜索：timeout')).toBeTruthy();
    expect(screen.getByText('过滤图层：ERROR')).toBeTruthy();
    expect(screen.queryByText('高亮图层：WARN')).toBeNull();

    fireEvent.click(screen.getByText('过滤图层：ERROR'));
    expect(onSelectLayer).toHaveBeenCalledWith('f1');

    fireEvent.click(screen.getByLabelText('取消搜索过滤'));
    expect(onClearSearchFilter).toHaveBeenCalled();

    fireEvent.click(screen.getByLabelText('移除过滤图层 过滤图层'));
    expect(onRemoveLayer).toHaveBeenCalledWith('f1');
  });
});
