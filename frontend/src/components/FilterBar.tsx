import React from 'react';
import {
  Braces,
  Clock3,
  Filter,
  FoldVertical,
  Layers,
  ListFilter,
  Replace,
  Search,
  X,
} from 'lucide-react';
import type { LayerRegistryEntry, LogLayer, SearchConfig } from '../types';
import { LayerType } from '../types';
import { getQuickLevels, isFilteringLayer, isQuickLevelLayer } from '../utils/levelFilter';
import { buildLayersById, isLayerEffectivelyEnabled } from '../utils/layerEnabled';
import { formatShortcut } from '../constants/shortcuts';

interface FilterBarProps {
  layers: LogLayer[];
  registry?: Record<string, LayerRegistryEntry>;
  searchQuery: string;
  searchConfig: SearchConfig;
  onSelectLayer: (id: string) => void;
  onRemoveLayer: (id: string) => void;
  onClearSearchFilter: () => void;
  /** 当前文件隐藏段数量（>0 时显示全部折叠按钮） */
  hiddenRunCount?: number;
  /** 当前已展开隐藏段数量（0 时按钮禁用） */
  expandedRunCount?: number;
  onCollapseAll?: () => void;
}

const LAYER_ICONS: Partial<Record<LayerType, React.ReactNode>> = {
  FILTER: <ListFilter size={11} />,
  JSON_FIELD: <Braces size={11} />,
  LEVEL: <Layers size={11} />,
  RANGE: <ListFilter size={11} />,
  TIME_RANGE: <Clock3 size={11} />,
  TIME_RANGE_FILTER: <Clock3 size={11} />,
  RELATIVE_TIME_FILTER: <Clock3 size={11} />,
  TRANSFORM: <Replace size={11} />,
};

const JSON_OPERATOR_SYMBOLS: Record<string, string> = {
  equals: '=',
  contains: '包含',
  regex: '匹配',
  gt: '>',
  lt: '<',
};

const RELATIVE_TIME_UNITS: Record<string, string> = {
  minutes: '分钟',
  hours: '小时',
  days: '天',
};

function jsonFieldDetail(config: Record<string, any>): string {
  const field = typeof config.field === 'string' ? config.field.trim() : '';
  if (!field) return '';
  const operator =
    typeof config.operator === 'string' && config.operator ? config.operator : 'equals';
  if (operator === 'exists') return `${field} 存在`;
  const rawValue = config.value;
  const value =
    typeof rawValue === 'number' && Number.isFinite(rawValue)
      ? String(rawValue)
      : typeof rawValue === 'string'
        ? rawValue.trim()
        : '';
  if (!value) return field;
  const symbol = JSON_OPERATOR_SYMBOLS[operator] ?? operator;
  return `${field} ${symbol} ${value}`;
}

function timeRangeDetail(config: Record<string, any>, startKey: string, endKey: string): string {
  const start = typeof config[startKey] === 'string' ? config[startKey].trim() : '';
  const end = typeof config[endKey] === 'string' ? config[endKey].trim() : '';
  if (!start && !end) return '';
  return `${start || '不限'} ~ ${end || '不限'}`;
}

function relativeTimeDetail(config: Record<string, any>): string {
  const unit = typeof config.unit === 'string' ? config.unit : '';
  const unitLabel = RELATIVE_TIME_UNITS[unit];
  if (!unitLabel) return '';
  const rawValue = config.value;
  const value =
    typeof rawValue === 'number' && Number.isFinite(rawValue)
      ? String(rawValue)
      : typeof rawValue === 'string'
        ? rawValue.trim()
        : '';
  if (!value) return '';
  const anchor = config.anchor === 'latest' ? '（最新日志）' : '';
  return `最近 ${value} ${unitLabel}${anchor}`;
}

function layerLabel(layer: LogLayer): string {
  if (isQuickLevelLayer(layer)) {
    const levels = getQuickLevels([layer]);
    return `等级：${levels.join(' / ') || '无'}`;
  }
  const config = layer.config || {};
  let detail: string;
  if (layer.type === LayerType.JSON_FIELD) {
    detail = jsonFieldDetail(config);
  } else if (layer.type === LayerType.TIME_RANGE) {
    detail = timeRangeDetail(config, 'start', 'end');
  } else if (layer.type === LayerType.TIME_RANGE_FILTER) {
    detail = timeRangeDetail(config, 'start_time', 'end_time');
  } else if (layer.type === LayerType.RELATIVE_TIME_FILTER) {
    detail = relativeTimeDetail(config);
  } else if (layer.type === LayerType.RANGE) {
    const start = config.start;
    const end = config.end;
    const valid = (value: unknown) =>
      (typeof value === 'number' && Number.isFinite(value)) ||
      (typeof value === 'string' && value.trim() !== '');
    detail = valid(start) && valid(end) ? `${start} ~ ${end}` : '';
  } else if (layer.type === LayerType.TRANSFORM) {
    const find = typeof config.find === 'string' ? config.find.trim() : '';
    const replace = typeof config.replace === 'string' ? config.replace : '';
    detail = find ? `${find} → ${replace || '空'}` : '';
  } else {
    detail =
      (typeof config.query === 'string' && config.query) ||
      (typeof config.pattern === 'string' && config.pattern) ||
      (Array.isArray(config.levels) && config.levels.join(' / ')) ||
      '';
  }
  return detail ? `${layer.name}：${detail}` : layer.name;
}

export const FilterBar: React.FC<FilterBarProps> = ({
  layers,
  registry,
  searchQuery,
  searchConfig,
  onSelectLayer,
  onRemoveLayer,
  onClearSearchFilter,
  hiddenRunCount = 0,
  expandedRunCount = 0,
  onCollapseAll,
}) => {
  const layersById = buildLayersById(layers);
  const activeLayers = layers.filter(
    (layer) => isFilteringLayer(layer, registry) && isLayerEffectivelyEnabled(layer, layersById),
  );
  const searchFiltering = searchConfig.mode === 'filter' && Boolean(searchQuery.trim());
  const isEmpty = activeLayers.length === 0 && !searchFiltering;

  return (
    <div
      className="flex h-7 items-center gap-1.5 px-2 border-b border-theme-subtle bg-theme-surface text-[11px] text-theme-secondary overflow-x-auto overflow-y-hidden custom-scrollbar shrink-0"
      data-testid="filter-bar"
      data-empty={isEmpty ? 'true' : 'false'}
      aria-label="当前过滤条件"
    >
      <span className="flex items-center gap-1 text-theme-muted shrink-0">
        <Filter size={11} />
        过滤
      </span>

      {isEmpty && (
        <span className="text-theme-muted" data-testid="filter-bar-empty">
          无过滤条件
        </span>
      )}

      {searchFiltering && (
        <span className="flex items-center gap-1 rounded border border-theme-accent/30 bg-theme-accent/10 text-theme-accent-text px-1.5 py-0.5 shrink-0">
          <Search size={10} />
          搜索：{searchQuery.trim()}
          <button
            type="button"
            onClick={onClearSearchFilter}
            className="ml-0.5 rounded hover:bg-theme-accent/20 p-0.5"
            aria-label="取消搜索过滤"
            title="取消搜索过滤（保留搜索词）"
          >
            <X size={10} />
          </button>
        </span>
      )}

      {activeLayers.map((layer) => (
        <span
          key={layer.id}
          className="flex items-center gap-1 rounded border border-theme-default bg-theme-elevated px-1.5 py-0.5 shrink-0 max-w-[260px]"
        >
          <button
            type="button"
            onClick={() => onSelectLayer(layer.id)}
            className="flex items-center gap-1 min-w-0 hover:text-theme-primary"
            title={`打开图层配置：${layer.name}`}
          >
            {LAYER_ICONS[layer.type] ?? <Layers size={11} />}
            <span className="truncate">{layerLabel(layer)}</span>
          </button>
          <button
            type="button"
            onClick={() => onRemoveLayer(layer.id)}
            className="rounded hover:bg-theme-danger/15 hover:text-theme-danger p-0.5"
            aria-label={`移除过滤图层 ${layer.name}`}
            title="移除该过滤图层"
          >
            <X size={10} />
          </button>
        </span>
      ))}

      {hiddenRunCount > 0 && (
        <button
          type="button"
          onClick={() => onCollapseAll?.()}
          disabled={expandedRunCount === 0}
          aria-label="全部折叠隐藏段"
          title={`全部折叠隐藏段 (${formatShortcut('Mod+Alt+[')})`}
          className="ml-auto flex items-center gap-1 rounded px-1.5 py-0.5 shrink-0 cursor-pointer text-theme-secondary hover:bg-theme-hover hover:text-theme-primary disabled:opacity-40 disabled:cursor-not-allowed focus-visible:outline focus-visible:outline-2 focus-visible:outline-theme-focus"
        >
          <FoldVertical size={11} aria-hidden="true" />
          <span>全部折叠</span>
        </button>
      )}
    </div>
  );
};
