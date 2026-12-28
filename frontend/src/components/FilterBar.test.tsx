import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { FilterBar } from './FilterBar';
import { LayerType, type LayerRegistryEntry, type LogLayer, type SearchConfig } from '../types';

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

  it('祖先文件夹禁用时子过滤层不展示为过滤条件', () => {
    const disabledFolder: LogLayer = {
      id: 'folder-1',
      name: '禁用分组',
      type: LayerType.FOLDER,
      enabled: false,
      config: {},
    };
    const hiddenFilter: LogLayer = {
      ...filterLayer,
      id: 'hidden-child',
      groupId: 'folder-1',
    };
    render(
      <FilterBar
        layers={[disabledFolder, hiddenFilter]}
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
    expect(screen.queryByText('过滤图层：ERROR')).toBeNull();
  });

  it('仅启用 JSON 字段过滤时不显示空态，展示字段摘要并支持选中/移除', () => {
    const onSelectLayer = vi.fn();
    const onRemoveLayer = vi.fn();
    const jsonLayer: LogLayer = {
      id: 'j1',
      name: 'JSON 过滤',
      type: 'JSON_FIELD' as LayerType,
      enabled: true,
      config: { field: 'user.name', operator: 'equals', value: 'alice' },
    };
    render(
      <FilterBar
        layers={[jsonLayer, highlightLayer]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={onSelectLayer}
        onRemoveLayer={onRemoveLayer}
        onClearSearchFilter={vi.fn()}
      />,
    );

    const bar = screen.getByTestId('filter-bar');
    expect(bar.getAttribute('data-empty')).toBe('false');
    expect(screen.queryByText('无过滤条件')).toBeNull();
    expect(screen.getByText('JSON 过滤：user.name = alice')).toBeTruthy();

    fireEvent.click(screen.getByText('JSON 过滤：user.name = alice'));
    expect(onSelectLayer).toHaveBeenCalledWith('j1');

    fireEvent.click(screen.getByLabelText('移除过滤图层 JSON 过滤'));
    expect(onRemoveLayer).toHaveBeenCalledWith('j1');
  });

  it('JSON exists、时间范围与相对时间过滤展示可读摘要', () => {
    const layers: LogLayer[] = [
      {
        id: 'j2',
        name: 'JSON 过滤',
        type: 'JSON_FIELD' as LayerType,
        enabled: true,
        config: { field: 'ctx.id', operator: 'exists' },
      },
      {
        id: 'tr1',
        name: '时间范围过滤',
        type: 'TIME_RANGE_FILTER' as LayerType,
        enabled: true,
        config: { start_time: '2026-01-01T00:00:00', end_time: '' },
      },
      {
        id: 'rel1',
        name: '相对过滤',
        type: 'RELATIVE_TIME_FILTER' as LayerType,
        enabled: true,
        config: { unit: 'hours', value: '3' },
      },
      {
        id: 'rel2',
        name: '相对过滤-最新',
        type: 'RELATIVE_TIME_FILTER' as LayerType,
        enabled: true,
        config: { unit: 'hours', value: '3', anchor: 'latest' },
      },
    ];
    render(
      <FilterBar
        layers={layers}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );

    expect(screen.getByText('JSON 过滤：ctx.id 存在')).toBeTruthy();
    expect(screen.getByText('时间范围过滤：2026-01-01T00:00:00 ~ 不限')).toBeTruthy();
    expect(screen.getByText('相对过滤：最近 3 小时')).toBeTruthy();
    expect(screen.getByText('相对过滤-最新：最近 3 小时（最新日志）')).toBeTruthy();
  });

  it('自定义时间范围图层展示起止摘要，无边界时回退图层名', () => {
    const layers: LogLayer[] = [
      {
        id: 'tc1',
        name: '自定义时间',
        type: 'TIME_RANGE' as LayerType,
        enabled: true,
        config: {
          pattern: '^(\\d{4}-\\d{2}-\\d{2})',
          start: '2026-01-01 00:00:00',
          end: '',
        },
      },
      {
        id: 'tc2',
        name: '自定义时间 2',
        type: 'TIME_RANGE' as LayerType,
        enabled: true,
        config: { pattern: '^(\\d{4}-\\d{2}-\\d{2})', start: '', end: '' },
      },
    ];
    render(
      <FilterBar
        layers={layers}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );

    expect(screen.getByText('自定义时间：2026-01-01 00:00:00 ~ 不限')).toBeTruthy();
    expect(screen.getByText('自定义时间 2')).toBeTruthy();
    expect(screen.queryByText(/\\^\(\\d/)).toBeNull();
  });

  it('过滤图层缺少关键配置时回退为图层名称', () => {
    const layers: LogLayer[] = [
      {
        id: 'j3',
        name: 'JSON 过滤',
        type: 'JSON_FIELD' as LayerType,
        enabled: true,
        config: {},
      },
      {
        id: 'rel2',
        name: '相对过滤',
        type: 'RELATIVE_TIME_FILTER' as LayerType,
        enabled: true,
        config: {},
      },
    ];
    render(
      <FilterBar
        layers={layers}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );

    expect(screen.getByText('JSON 过滤')).toBeTruthy();
    expect(screen.getByText('相对过滤')).toBeTruthy();
  });

  it('按 registry category 展示插件过滤/转换图层，排除渲染图层', () => {
    const entry = (type: string, category: string): LayerRegistryEntry => ({
      type,
      display_name: type,
      description: '',
      icon: 'filter',
      ui_schema: [],
      is_builtin: false,
      category,
    });
    const registry: Record<string, LayerRegistryEntry> = {
      'acme:filter': entry('acme:filter', 'filtering'),
      'acme:transform': entry('acme:transform', 'transform'),
      'acme:highlight': entry('acme:highlight', 'rendering'),
    };
    const layers: LogLayer[] = [
      {
        id: 'pf',
        name: '插件过滤',
        type: 'acme:filter' as LayerType,
        enabled: true,
        config: { query: 'boom' },
      },
      {
        id: 'pt',
        name: '插件转换',
        type: 'acme:transform' as LayerType,
        enabled: true,
        config: { find: 'secret' },
      },
      {
        id: 'ph',
        name: '插件高亮',
        type: 'acme:highlight' as LayerType,
        enabled: true,
        config: { query: 'warn' },
      },
    ];
    const onSelectLayer = vi.fn();
    const onRemoveLayer = vi.fn();
    render(
      <FilterBar
        layers={layers}
        registry={registry}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={onSelectLayer}
        onRemoveLayer={onRemoveLayer}
        onClearSearchFilter={vi.fn()}
      />,
    );

    expect(screen.getByText('插件过滤：boom')).toBeTruthy();
    expect(screen.getByText('插件转换')).toBeTruthy();
    expect(screen.queryByText('插件高亮：warn')).toBeNull();

    fireEvent.click(screen.getByText('插件过滤：boom'));
    expect(onSelectLayer).toHaveBeenCalledWith('pf');
    fireEvent.click(screen.getByLabelText('移除过滤图层 插件转换'));
    expect(onRemoveLayer).toHaveBeenCalledWith('pt');
  });

  it('未提供 registry 时插件图层保持不显示', () => {
    const plugin: LogLayer = {
      id: 'pf2',
      name: '插件过滤',
      type: 'acme:filter' as LayerType,
      enabled: true,
      config: { query: 'boom' },
    };
    render(
      <FilterBar
        layers={[plugin]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );
    expect(screen.getByTestId('filter-bar').getAttribute('data-empty')).toBe('true');
    expect(screen.queryByText('插件过滤：boom')).toBeNull();
  });

  it('展示 RANGE 范围与 TRANSFORM 查找替换摘要', () => {
    const layers: LogLayer[] = [
      {
        id: 'r1',
        name: '范围图层',
        type: LayerType.RANGE,
        enabled: true,
        config: { start: 10, end: 20 },
      },
      {
        id: 't1',
        name: '替换图层',
        type: LayerType.TRANSFORM,
        enabled: true,
        config: { find: 'secret', replace: '***' },
      },
      {
        id: 'r2',
        name: '空范围',
        type: LayerType.RANGE,
        enabled: true,
        config: {},
      },
      {
        id: 't2',
        name: '空替换',
        type: LayerType.TRANSFORM,
        enabled: true,
        config: {},
      },
    ];
    render(
      <FilterBar
        layers={layers}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
      />,
    );

    expect(screen.getByText('范围图层：10 ~ 20')).toBeTruthy();
    expect(screen.getByText('替换图层：secret → ***')).toBeTruthy();
    expect(screen.getByText('空范围')).toBeTruthy();
    expect(screen.getByText('空替换')).toBeTruthy();
  });

  it('存在隐藏段时显示全部折叠按钮，无展开段禁用，点击触发回调', () => {
    const onCollapseAll = vi.fn();
    const { rerender } = render(
      <FilterBar
        layers={[]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
        hiddenRunCount={2}
        expandedRunCount={0}
        onCollapseAll={onCollapseAll}
      />,
    );
    const disabled = screen.getByRole('button', { name: '全部折叠隐藏段' }) as HTMLButtonElement;
    expect(disabled.disabled).toBe(true);
    expect(disabled.getAttribute('title')).toContain('全部折叠隐藏段');

    rerender(
      <FilterBar
        layers={[]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
        hiddenRunCount={2}
        expandedRunCount={1}
        onCollapseAll={onCollapseAll}
      />,
    );
    const enabled = screen.getByRole('button', { name: '全部折叠隐藏段' }) as HTMLButtonElement;
    expect(enabled.disabled).toBe(false);
    fireEvent.click(enabled);
    expect(onCollapseAll).toHaveBeenCalledTimes(1);

    rerender(
      <FilterBar
        layers={[]}
        searchQuery=""
        searchConfig={config}
        onSelectLayer={vi.fn()}
        onRemoveLayer={vi.fn()}
        onClearSearchFilter={vi.fn()}
        hiddenRunCount={0}
        expandedRunCount={0}
        onCollapseAll={onCollapseAll}
      />,
    );
    expect(screen.queryByRole('button', { name: '全部折叠隐藏段' })).toBeNull();
  });
});
