// 前端渲染器注册表（图层协议 v2，design D5）
// type → render(content, config) → {segments, rowStyle}
// 渲染器为纯函数；所有调用经错误隔离包装，单个渲染器异常不影响其他图层与日志显示。
import { HighlightSegment, Renderer, RenderResult } from './types';
import { JSON_STRUCTURED_TYPE, jsonStructuredRenderer } from './jsonRenderer';
import { JSON_FIELD_HIGHLIGHT_TYPE, jsonFieldHighlightRenderer } from './jsonHighlightRenderer';
import { tintBackground } from './color';
import { translateRustRegex } from '../utils/regexCompat';
import type {
  WidgetRenderInput,
  WidgetRenderOutput,
  WidgetRenderer,
} from '../hooks/usePluginWidgets';

type RendererRegistry = Map<string, Renderer>;

const registry: RendererRegistry = new Map();

/** 注册渲染器（覆盖同 type） */
export function registerRenderer(type: string, renderer: Renderer): void {
  registry.set(type, renderer);
}

/** 获取渲染器，未注册返回 undefined */
export function getRenderer(type: string): Renderer | undefined {
  return registry.get(type);
}

/** 空结果：错误隔离降级目标 */
const NOOP_RESULT: RenderResult = { segments: [], rowStyle: undefined };

/**
 * 错误隔离渲染入口：未注册或渲染器抛错 → 降级为 no-op。
 * 渲染器内部只产出原始 segments（可重叠），由消费方 mergeHighlights 排序消解。
 */
export function renderWithIsolation(type: string, content: string, config: unknown): RenderResult {
  const renderer = registry.get(type);
  if (!renderer) return NOOP_RESULT;
  try {
    const result = renderer(content, config);
    return {
      segments: Array.isArray(result.segments) ? result.segments : [],
      rowStyle: result.rowStyle ?? undefined,
    };
  } catch {
    return NOOP_RESULT;
  }
}

/** 有界 LRU 渲染结果缓存（跨行复用，design D3）：命中即 delete+set 刷新最近使用 */
export interface RenderCache {
  get(key: string): RenderResult | undefined;
  set(key: string, value: RenderResult): void;
  readonly size: number;
}

/**
 * 创建有界 LRU 缓存：Map 迭代序即最近使用序。
 * - get 命中时 delete+set 刷新 recency；未命中返回 undefined。
 * - set 超出 limit 时淘汰最久未用（迭代序首项）。
 */
export function createRenderCache(limit = 500): RenderCache {
  const map = new Map<string, RenderResult>();
  return {
    get(key) {
      const value = map.get(key);
      if (value === undefined) return undefined;
      // 刷新最近使用，维持 LRU 序
      map.delete(key);
      map.set(key, value);
      return value;
    },
    set(key, value) {
      if (map.has(key)) map.delete(key);
      map.set(key, value);
      // 超出上限淘汰最久未用条目
      if (map.size > limit) {
        const oldest = map.keys().next().value;
        if (oldest !== undefined) map.delete(oldest);
      }
    },
    get size() {
      return map.size;
    },
  };
}

/**
 * 渲染结果缓存 key：content + 配置序列化签名（JSON）。
 * 同内容同配置 → 一致 key（可命中共享）；配置或内容变化 → key 不同（不串用旧结果）。
 */
export function buildRenderKey(content: string, configs: unknown[]): string {
  return content + '\u0000' + JSON.stringify(configs);
}

/** 跨行渲染结果缓存实例：key 含配置签名，配置变化自然 miss；LRU 有界淘汰 */
const renderCache = createRenderCache();

/**
 * 多图层组合渲染：按顺序应用多个渲染器，聚合 segments 与 rowStyle。
 * 单个图层失败不影响其余图层。
 * 顶层入口统一走 LRU 缓存：相同内容+相同配置直接复用缓存引用（视为不可变，调用方不得修改）。
 */
export function renderLayers(
  types: string[],
  content: string,
  configs: unknown[],
  configSignature?: string,
): RenderResult {
  // 计划已预计算签名时直接复用，避免每行 JSON.stringify(configs)。
  // 缓存 key 必须同时包含渲染器类型：不同图层类型可能拥有相同的配置与计划签名，
  // 只按内容+配置缓存会让先渲染的类型污染后渲染的类型（segments/rowStyle 串用）。
  const key =
    types.join('\u0000') +
    '\u0000' +
    content +
    '\u0000' +
    (configSignature ?? JSON.stringify(configs));
  const cached = renderCache.get(key);
  if (cached) return cached;
  const segments: HighlightSegment[] = [];
  let rowStyle: RenderResult['rowStyle'];
  types.forEach((type, i) => {
    const result = renderWithIsolation(type, content, configs[i]);
    segments.push(...result.segments);
    if (result.rowStyle) {
      rowStyle = rowStyle ? { ...rowStyle, ...result.rowStyle } : result.rowStyle;
    }
  });
  const result: RenderResult = { segments, rowStyle };
  renderCache.set(key, result);
  return result;
}

// === 内置渲染器 ===

interface TextMatchConfig {
  query?: string;
  pattern?: string;
  regex?: boolean;
  caseSensitive?: boolean;
  wholeWord?: boolean;
  color?: string;
  opacity?: number;
  [key: string]: unknown;
}

/** 从 config 解析匹配文本（query 优先，兼容 pattern） */
function matchSource(config: TextMatchConfig): string {
  return (config.query ?? config.pattern ?? '') as string;
}

/** 匹配正则缓存上限：跨行复用同一 query/配置的编译结果 */
const MATCHER_CACHE_LIMIT = 256;
const matcherCache = new Map<string, RegExp>();

/** 构造匹配用正则：字面量转义或透传 regex，默认大小写不敏感；matchAll 需要 g 标志（global=true 时追加） */
export function buildMatcher(source: string, config: TextMatchConfig, global = false): RegExp {
  const key = [
    global ? 'g' : '-',
    config.regex ? 'r' : 'l',
    config.caseSensitive ? 's' : 'i',
    config.wholeWord ? 'w' : '-',
    source,
  ].join('\u0000');
  const cached = matcherCache.get(key);
  if (cached) {
    // 命中后移到末尾，保持 LRU 序
    matcherCache.delete(key);
    matcherCache.set(key, cached);
    return cached;
  }

  const baseFlags = config.caseSensitive ? '' : 'i';
  const flags = global && !baseFlags.includes('g') ? baseFlags + 'g' : baseFlags;
  const raw = config.regex ? source : source.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  // 兼容后端宽松正则（(?i)/(?-i)/(?P<name>...) 等）；无法等价转换时抛错由错误隔离降级。
  const translated = translateRustRegex(raw, flags);
  if (!translated) throw new SyntaxError('unsupported regex construct for local rendering');
  const base = new RegExp(translated.source, translated.flags);
  let matcher = base;
  if (config.wholeWord) {
    // 与后端 search::is_word_char 一致：Unicode 字母/数字/下划线为词字符（lookbehind 不吞前导分隔符）
    try {
      const unicodeFlags = translated.flags.includes('u')
        ? translated.flags
        : `${translated.flags}u`;
      matcher = new RegExp(`(?<![\\p{L}\\p{N}_])(${base.source})(?![\\p{L}\\p{N}_])`, unicodeFlags);
    } catch {
      matcher = new RegExp(`(?:^|[^\\w])(${base.source})(?=$|[^\\w])`, translated.flags);
    }
  }

  matcherCache.set(key, matcher);
  if (matcherCache.size > MATCHER_CACHE_LIMIT) {
    const oldest = matcherCache.keys().next().value;
    if (oldest !== undefined) matcherCache.delete(oldest);
  }
  return matcher;
}

/** 提取匹配区间：wholeWord 包裹时正文在 group 1，需排除前导非单词字符 */
function matchedSpan(m: RegExpExecArray, wholeWord = false): [number, number] {
  if (wholeWord && m[1] !== undefined) {
    const start = m.index + (m[0].length - m[1].length);
    return [start, start + m[1].length];
  }
  return [m.index, m.index + m[0].length];
}

function defaultSegments(): { color: string; opacity: number; isSearch: boolean } {
  return { color: '#3b82f6', opacity: 100, isSearch: false };
}

/** HIGHLIGHT：按 pattern/query 匹配，逐段高亮 */
registerRenderer('HIGHLIGHT', ((content: string, rawConfig: unknown): RenderResult => {
  const config = (rawConfig ?? {}) as TextMatchConfig;
  const source = matchSource(config);
  if (!source) return { segments: [] };
  const re = buildMatcher(source, config, true);
  const { color, opacity, isSearch } = { ...defaultSegments(), ...pickStyle(config) };
  const segments: HighlightSegment[] = [];
  for (const m of content.matchAll(re)) {
    const [start, end] = matchedSpan(m as unknown as RegExpExecArray, Boolean(config.wholeWord));
    if (end > start) segments.push({ start, end, color, opacity, isSearch });
  }
  return { segments };
}) as Renderer);

function pickStyle(config: TextMatchConfig): { color: string; opacity: number; isSearch: boolean } {
  const base = defaultSegments();
  return {
    color: (config.color as string) ?? base.color,
    opacity: (config.opacity as number) ?? base.opacity,
    isSearch: (config.isSearch as boolean) ?? base.isSearch,
  };
}

/** ROWTINT：匹配则整行着色，按 opacity 生成半透明背景 */
registerRenderer('ROWTINT', ((content: string, rawConfig: unknown): RenderResult => {
  const config = (rawConfig ?? {}) as TextMatchConfig;
  const source = matchSource(config);
  if (!source) return { segments: [], rowStyle: undefined };
  const re = buildMatcher(source, config);
  if (!re.test(content)) return { segments: [], rowStyle: undefined };
  const color = typeof config.color === 'string' ? config.color : '#3b82f6';
  return {
    segments: [],
    rowStyle: { backgroundColor: tintBackground(color, config.opacity) },
  };
}) as Renderer);

/** LEVEL：按日志级别着色（默认配色，可按 config.levels 覆盖） */ const LEVEL_DEFAULTS: Record<
  string,
  string
> = {
  ERROR: '#ef4444',
  WARN: '#f59e0b',
  INFO: '#3b82f6',
  DEBUG: '#10b981',
  TRACE: '#8b5cf6',
  FATAL: '#dc2626',
};

const LEVEL_MATCHER_CACHE_LIMIT = 64;
const levelMatcherCache = new Map<string, RegExp>();

/** 取级别整词匹配正则：有界缓存跨可见行复用，避免每行每级别重新编译 */
export function getLevelMatcher(level: string): RegExp {
  const cached = levelMatcherCache.get(level);
  if (cached) {
    // 命中移到末尾保持 LRU 序（与 matcherCache 一致），避免高频级别被新级别挤出
    levelMatcherCache.delete(level);
    levelMatcherCache.set(level, cached);
    return cached;
  }
  const escaped = level.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  let matcher: RegExp;
  try {
    matcher = new RegExp(`(?<![\\p{L}\\p{N}_])${escaped}(?![\\p{L}\\p{N}_])`, 'giu');
  } catch {
    matcher = new RegExp(`\\b${escaped}\\b`, 'gi');
  }
  levelMatcherCache.set(level, matcher);
  if (levelMatcherCache.size > LEVEL_MATCHER_CACHE_LIMIT) {
    const oldest = levelMatcherCache.keys().next().value;
    if (oldest !== undefined) levelMatcherCache.delete(oldest);
  }
  return matcher;
}

registerRenderer('LEVEL', ((content: string, rawConfig: unknown): RenderResult => {
  const config = (rawConfig ?? {}) as TextMatchConfig & { levels?: string[] };
  const levels = Array.isArray(config.levels) ? config.levels : Object.keys(LEVEL_DEFAULTS);
  const segments: HighlightSegment[] = [];
  for (const level of levels) {
    if (typeof level !== 'string' || !level) continue;
    const color = LEVEL_DEFAULTS[level] ?? (config.color as string) ?? '#3b82f6';
    const matcher = getLevelMatcher(level);
    matcher.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = matcher.exec(content)) !== null) {
      if (match[0].length > 0) {
        segments.push({
          start: match.index,
          end: match.index + match[0].length,
          color,
          opacity: 100,
          isSearch: false,
        });
      } else {
        matcher.lastIndex += 1;
      }
    }
  }
  return { segments };
}) as Renderer);

/** JSON_STRUCTURED：可见 JSON Lines 行的 key/value 着色 */
registerRenderer(JSON_STRUCTURED_TYPE, jsonStructuredRenderer);

/** JSON_FIELD_HIGHLIGHT：按 JSON 字段条件给可见行着色 */
registerRenderer(JSON_FIELD_HIGHLIGHT_TYPE, jsonFieldHighlightRenderer);

type WidgetRendererRegistry = Map<string, WidgetRenderer>;
const widgetRegistry: WidgetRendererRegistry = new Map();

export function registerWidgetRenderer(rendererId: string, renderer: WidgetRenderer): void {
  widgetRegistry.set(rendererId, renderer);
}

export function getWidgetRenderer(rendererId: string): WidgetRenderer | undefined {
  return widgetRegistry.get(rendererId);
}

const DEFAULT_WIDGET_OUTPUT: WidgetRenderOutput = {};

export function renderWidgetWithIsolation(
  rendererId: string,
  input: WidgetRenderInput,
): WidgetRenderOutput | undefined {
  if (!rendererId) return undefined;
  const renderer = widgetRegistry.get(rendererId);
  if (!renderer) return undefined;
  try {
    return renderer(input) ?? DEFAULT_WIDGET_OUTPUT;
  } catch {
    return DEFAULT_WIDGET_OUTPUT;
  }
}
