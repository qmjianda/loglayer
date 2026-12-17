import { describe, expect, it } from 'vitest';
import { LayerType, type LayerRegistryEntry, type LogLayer } from '../types';
import {
  QUICK_LEVEL_LAYER_ID,
  getQuickLevels,
  isFilteringLayer,
  isQuickLevelLayer,
} from './levelFilter';

describe('levelFilter', () => {
  it('读取历史快速等级图层的启用等级，未启用时返回空', () => {
    const quick: LogLayer = {
      id: QUICK_LEVEL_LAYER_ID,
      name: '等级快速过滤',
      type: LayerType.LEVEL,
      enabled: true,
      config: { levels: ['ERROR', 'WARN'], quickLevelFilter: true },
    };
    expect(isQuickLevelLayer(quick)).toBe(true);
    expect(getQuickLevels([quick])).toEqual(['ERROR', 'WARN']);
    expect(getQuickLevels([{ ...quick, enabled: false }])).toEqual([]);
    expect(getQuickLevels([quick])).not.toContain(undefined as unknown as string);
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
