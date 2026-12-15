import { describe, expect, it } from 'vitest';
import { LayerType, type LayerRegistryEntry, type LogLayer } from '../types';
import {
  QUICK_LEVEL_LAYER_ID,
  getQuickLevels,
  isFilteringLayer,
  toggleQuickLevel,
} from './levelFilter';

const base: LogLayer[] = [];

describe('levelFilter', () => {
  it('创建快速等级图层并清空后删除', () => {
    let layers = toggleQuickLevel(base, 'ERROR');
    expect(layers).toHaveLength(1);
    expect(layers[0].id).toBe(QUICK_LEVEL_LAYER_ID);
    expect(getQuickLevels(layers)).toEqual(['ERROR']);

    layers = toggleQuickLevel(layers, 'WARN');
    expect(getQuickLevels(layers)).toEqual(['ERROR', 'WARN']);

    layers = toggleQuickLevel(layers, 'ERROR');
    expect(getQuickLevels(layers)).toEqual(['WARN']);

    layers = toggleQuickLevel(layers, 'WARN');
    expect(layers).toHaveLength(0);
  });

  it('保留其他图层并稳定排序', () => {
    const other: LogLayer = {
      id: 'manual',
      name: '手建',
      type: LayerType.FILTER,
      enabled: true,
      config: { query: 'x' },
    };
    let layers = toggleQuickLevel([other], 'INFO');
    layers = toggleQuickLevel(layers, 'FATAL');
    expect(layers.find((layer) => layer.id === 'manual')).toBeTruthy();
    expect(getQuickLevels(layers)).toEqual(['FATAL', 'INFO']);
  });

  it('只把启用的数据层视为过滤条件', () => {
    const filter: LogLayer = {
      id: 'f',
      name: '过滤',
      type: LayerType.FILTER,
      enabled: true,
      config: { query: 'x' },
    };
    const highlight: LogLayer = {
      id: 'h',
      name: '高亮',
      type: LayerType.HIGHLIGHT,
      enabled: true,
      config: { query: 'x' },
    };
    expect(isFilteringLayer(filter)).toBe(true);
    expect(isFilteringLayer({ ...filter, enabled: false })).toBe(false);
    expect(isFilteringLayer(highlight)).toBe(false);
  });

  it('把 JSON 字段过滤与时间过滤图层视为过滤条件，排除渲染层与系统层', () => {
    const make = (type: string): LogLayer => ({
      id: `id-${type}`,
      name: type,
      type: type as LayerType,
      enabled: true,
      config: {},
    });
    for (const type of ['JSON_FIELD', 'TIME_RANGE_FILTER', 'RELATIVE_TIME_FILTER']) {
      expect(isFilteringLayer(make(type))).toBe(true);
    }
    for (const type of ['HIGHLIGHT', 'ROWTINT', 'BOOKMARK', 'FOLDER']) {
      expect(isFilteringLayer(make(type))).toBe(false);
    }
    expect(isFilteringLayer({ ...make('JSON_FIELD'), enabled: false })).toBe(false);
  });

  it('按 registry category 识别插件过滤/转换图层', () => {
    const make = (type: string): LogLayer => ({
      id: `id-${type}`,
      name: type,
      type: type as LayerType,
      enabled: true,
      config: {},
    });
    const entry = (type: string, category: string): LayerRegistryEntry => ({
      type,
      display_name: type,
      description: '',
      icon: 'default',
      ui_schema: [],
      is_builtin: false,
      category,
    });
    const registry: Record<string, LayerRegistryEntry> = {
      'acme:filter': entry('acme:filter', 'filtering'),
      'acme:transform': entry('acme:transform', 'transform'),
      'acme:highlight': entry('acme:highlight', 'rendering'),
    };

    expect(isFilteringLayer(make('acme:filter'), registry)).toBe(true);
    expect(isFilteringLayer(make('acme:transform'), registry)).toBe(true);
    expect(isFilteringLayer(make('acme:highlight'), registry)).toBe(false);
    expect(isFilteringLayer(make('acme:unknown'), registry)).toBe(false);
    expect(isFilteringLayer({ ...make('acme:filter'), enabled: false }, registry)).toBe(false);
    // 未提供 registry 时保持原行为
    expect(isFilteringLayer(make('acme:filter'))).toBe(false);
  });
});
