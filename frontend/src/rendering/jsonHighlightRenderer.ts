import { tintBackground } from './color';
import type { RenderResult } from './types';
import { parseFiniteNumberText } from '../utils/numberText';
import { translateRustRegex } from '../utils/regexCompat';

export const JSON_FIELD_HIGHLIGHT_TYPE = 'JSON_FIELD_HIGHLIGHT';

const VALID_OPERATORS = new Set(['equals', 'contains', 'regex', 'exists', 'gt', 'lt']);
const DEFAULT_COLOR = '#ef4444';

interface HighlightCondition {
  field: string;
  operator: string;
  value: string;
  ignoreCase: boolean;
  regex?: RegExp;
  numberValue?: number;
  color: string;
  opacity: unknown;
}

function parseCondition(rawConfig: unknown): HighlightCondition | null {
  const config =
    rawConfig && typeof rawConfig === 'object' && !Array.isArray(rawConfig)
      ? (rawConfig as Record<string, unknown>)
      : {};
  const field = typeof config.field === 'string' ? config.field.trim() : '';
  if (!field) return null;
  const operator =
    typeof config.operator === 'string' && config.operator ? config.operator : 'equals';
  if (!VALID_OPERATORS.has(operator)) return null;

  const rawValue = config.value;
  const value =
    typeof rawValue === 'string'
      ? rawValue
      : rawValue === undefined || rawValue === null
        ? ''
        : String(rawValue);

  let regex: RegExp | undefined;
  let numberValue: number | undefined;
  if (operator !== 'exists') {
    if (value === '') return null;
    if (operator === 'regex') {
      try {
        const translated = translateRustRegex(value, '');
        if (!translated) return null;
        regex = new RegExp(translated.source, translated.flags);
      } catch {
        return null;
      }
    } else if (operator === 'gt' || operator === 'lt') {
      const parsed = parseFiniteNumberText(value);
      if (parsed === null) return null;
      numberValue = parsed;
    }
  }

  return {
    field,
    operator,
    value,
    ignoreCase: Boolean(config.ignoreCase),
    regex,
    numberValue,
    color: typeof config.color === 'string' && config.color.trim() ? config.color : DEFAULT_COLOR,
    opacity: config.opacity,
  };
}

function parseJsonObject(content: string): Record<string, unknown> | null {
  const trimmed = content.trim();
  if (!trimmed.startsWith('{')) return null;
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
    return parsed as Record<string, unknown>;
  } catch {
    return null;
  }
}

function resolveField(data: unknown, path: string): { found: boolean; value?: unknown } {
  if (!path) return { found: false };
  const segments = path.split('.');
  let current: unknown = data;
  let index = 0;
  while (index < segments.length) {
    if (Array.isArray(current)) {
      const segment = segments[index];
      if (!/^\d+$/.test(segment)) return { found: false };
      const itemIndex = Number(segment);
      if (itemIndex >= current.length) return { found: false };
      current = current[itemIndex];
      index += 1;
    } else if (current !== null && typeof current === 'object') {
      const record = current as Record<string, unknown>;
      let matchedEnd = -1;
      for (let end = segments.length; end > index; end--) {
        const key = segments.slice(index, end).join('.');
        if (Object.prototype.hasOwnProperty.call(record, key)) {
          current = record[key];
          matchedEnd = end;
          break;
        }
      }
      if (matchedEnd === -1) return { found: false };
      index = matchedEnd;
    } else {
      return { found: false };
    }
  }
  return { found: true, value: current };
}

function equalsValue(actual: unknown, value: string, ignoreCase: boolean): boolean {
  if (typeof actual === 'string') {
    return ignoreCase ? actual.toLowerCase() === value.toLowerCase() : actual === value;
  }
  if (typeof actual === 'boolean') return (actual ? 'true' : 'false') === value.toLowerCase();
  if (actual === null) return value.toLowerCase() === 'null';
  if (typeof actual === 'number') {
    const numeric = parseFiniteNumberText(value);
    return numeric !== null && actual === numeric;
  }
  return false;
}

function matchesCondition(condition: HighlightCondition, found: boolean, actual: unknown): boolean {
  if (condition.operator === 'exists') return found;
  if (!found) return false;
  switch (condition.operator) {
    case 'equals':
      return equalsValue(actual, condition.value, condition.ignoreCase);
    case 'contains':
      if (typeof actual !== 'string') return false;
      return condition.ignoreCase
        ? actual.toLowerCase().includes(condition.value.toLowerCase())
        : actual.includes(condition.value);
    case 'regex':
      return typeof actual === 'string' && condition.regex !== undefined
        ? condition.regex.test(actual)
        : false;
    case 'gt':
      return (
        typeof actual === 'number' &&
        Number.isFinite(actual) &&
        condition.numberValue !== undefined &&
        actual > condition.numberValue
      );
    case 'lt':
      return (
        typeof actual === 'number' &&
        Number.isFinite(actual) &&
        condition.numberValue !== undefined &&
        actual < condition.numberValue
      );
    default:
      return false;
  }
}

/**
 * JSON 字段高亮：按字段路径与条件对整行着色（仅 rowStyle，不产出 segments）。
 * 非法配置、非 JSON 行、字段缺失或类型不符返回空结果，不抛错。
 */
export function jsonFieldHighlightRenderer(content: string, rawConfig: unknown): RenderResult {
  const condition = parseCondition(rawConfig);
  if (!condition) return { segments: [] };
  const parsed = parseJsonObject(content);
  if (!parsed) return { segments: [] };
  const { found, value } = resolveField(parsed, condition.field);
  if (!matchesCondition(condition, found, value)) return { segments: [] };
  return {
    segments: [],
    rowStyle: { backgroundColor: tintBackground(condition.color, condition.opacity) },
  };
}
