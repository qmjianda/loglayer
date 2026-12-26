import { logger } from '../utils/logger';
import { useState, useEffect } from 'react';
import { getUiWidgets, getWidgetData } from '../bridge_client';
import {
  beginRequest,
  bindRequestContext,
  invalidateRequestScope,
  isRequestCurrent,
  useRequestScope,
} from '../store/requestScope';

export type WidgetSlot = 'sidebar' | 'inspector' | 'statusbar' | 'editor_toolbar';

const KNOWN_SLOTS: ReadonlySet<string> = new Set<string>([
  'sidebar',
  'inspector',
  'statusbar',
  'editor_toolbar',
]);

export function isKnownSlot(role: string): role is WidgetSlot {
  return KNOWN_SLOTS.has(role);
}

export interface UIWidgetInfo {
  type: string;
  plugin_id: string;
  display_name: string;
  description: string;
  slot: WidgetSlot;
  renderer_id: string;
  config: Record<string, unknown>;
  role: WidgetSlot;
  refresh_interval: number;
}

export interface UIWidgetData {
  text?: string;
  color?: string;
  tooltip?: string;
  icon?: string;
  extra?: Record<string, unknown>;
}

export interface WidgetRenderInput {
  data: UIWidgetData;
  config: Record<string, unknown>;
  widget: UIWidgetInfo;
}

export interface WidgetRenderOutput {
  text?: string;
  color?: string;
  tooltip?: string;
  icon?: string;
  className?: string;
}

export type WidgetRenderer = (input: WidgetRenderInput) => WidgetRenderOutput;

export const usePluginWidgets = (role: WidgetSlot) => {
  const [widgets, setWidgets] = useState<UIWidgetInfo[]>([]);
  const [widgetData, setWidgetData] = useState<Record<string, UIWidgetData>>({});

  const listScope = `plugin-widgets:list:${role}`;
  useRequestScope(listScope, role);
  const widgetsKey = widgets.map((widget) => widget.type).join('|');
  // 每个 widget 的数据请求按当前挂件集合上下文协调，切换角色/列表或卸载后旧结果过期。
  widgets.forEach((widget) =>
    bindRequestContext(`plugin-widgets:data:${role}:${widget.type}`, widgetsKey),
  );

  useEffect(() => {
    const token = beginRequest(listScope);
    const fetchWidgets = async () => {
      try {
        const raw = (await getUiWidgets()) as Array<Record<string, unknown>>;
        if (!isRequestCurrent(token)) return;
        const normalized = raw
          .map(normalizeWidgetInfo)
          .filter((w): w is UIWidgetInfo => w !== null && w.slot === role);
        setWidgets(normalized);
      } catch (e) {
        if (isRequestCurrent(token)) logger.error('PluginWidgets', 'Failed to fetch widgets:', e);
      }
    };

    fetchWidgets();
  }, [role, listScope]);

  useEffect(() => {
    const timers: number[] = [];
    const scopes: string[] = [];

    widgets.forEach((widget) => {
      if (!Number.isFinite(widget.refresh_interval) || widget.refresh_interval <= 0) return;
      const scope = `plugin-widgets:data:${role}:${widget.type}`;
      scopes.push(scope);

      const fetchOnce = async () => {
        const token = beginRequest(scope, widgetsKey);
        try {
          const raw = await getWidgetData(widget.type);
          // 忽略卸载/组件切换后及乱序返回的旧响应
          if (!isRequestCurrent(token)) return;
          setWidgetData((prev) => ({ ...prev, [widget.type]: normalizeWidgetData(raw) }));
        } catch (e) {
          if (isRequestCurrent(token)) {
            logger.error('PluginWidgets', `Failed to fetch data for ${widget.type}:`, e);
          }
        }
      };

      fetchOnce();
      const timer = window.setInterval(fetchOnce, widget.refresh_interval * 1000);
      timers.push(timer);
    });

    return () => {
      timers.forEach((t) => clearInterval(t));
      scopes.forEach((scope) => invalidateRequestScope(scope));
    };
  }, [widgets, role, widgetsKey]);

  return { widgets, widgetData };
};

function normalizeWidgetInfo(raw: Record<string, unknown>): UIWidgetInfo | null {
  const roleStr = asString(raw.role) ?? 'statusbar';
  const slotStr = asString(raw.slot) ?? roleStr;
  if (!isKnownSlot(slotStr)) return null;
  return {
    type: asString(raw.type) ?? '',
    plugin_id: asString(raw.plugin_id) ?? '',
    display_name: asString(raw.display_name) ?? '',
    description: asString(raw.description) ?? '',
    slot: slotStr,
    renderer_id: asString(raw.renderer_id) ?? '',
    config: asRecord(raw.config),
    role: isKnownSlot(roleStr) ? roleStr : slotStr,
    refresh_interval:
      typeof raw.refresh_interval === 'number' &&
      Number.isFinite(raw.refresh_interval) &&
      raw.refresh_interval > 0
        ? raw.refresh_interval
        : 0,
  };
}

function normalizeWidgetData(raw: Record<string, unknown>): UIWidgetData {
  const known = new Set(['text', 'color', 'tooltip', 'icon']);
  const extra: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(raw)) {
    if (!known.has(key)) extra[key] = value;
  }
  return {
    text: asString(raw.text),
    color: asString(raw.color),
    tooltip: asString(raw.tooltip),
    icon: asString(raw.icon),
    extra: Object.keys(extra).length > 0 ? extra : undefined,
  };
}

function asString(value: unknown): string | undefined {
  return typeof value === 'string' ? value : undefined;
}

function asRecord(value: unknown): Record<string, unknown> {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    return value as Record<string, unknown>;
  }
  return {};
}
