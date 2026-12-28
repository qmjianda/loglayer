import { LayerType, type LayerConfig } from '../types';
import { parseFiniteNumberText } from './numberText';
import { isRustOnlyFlagSyntax, translateRustRegex } from './regexCompat';

const JSON_OPERATORS = new Set(['equals', 'contains', 'regex', 'exists', 'gt', 'lt']);
// 后端时间边界仅把 10 位秒 / 13 位毫秒 Unix 时间戳解析为时间；其他数字不得静默通过校验。
const UNIX_BOUND_PATTERN = /^(?:\d{10}|\d{13})$/;
const RELATIVE_UNITS = new Set(['minutes', 'hours', 'days']);
const RELATIVE_ANCHORS = new Set(['now', 'latest']);
const STRPTIME_DIRECTIVES = new Set('aAbBcdfHIjmMpSUwWxXyYzZGVu'.split(''));

function invalidStrptimeFormat(format: string): boolean {
  for (let i = 0; i < format.length; i++) {
    if (format[i] !== '%') continue;
    if (i + 1 >= format.length) return true;
    const directive = format[i + 1];
    if (directive === '%') {
      i += 1;
      continue;
    }
    if (directive === 'E' || directive === 'O') {
      if (i + 2 >= format.length || !STRPTIME_DIRECTIVES.has(format[i + 2])) return true;
      i += 2;
      continue;
    }
    if (!STRPTIME_DIRECTIVES.has(directive)) return true;
    i += 1;
  }
  return false;
}

type ConfigRecord = Record<string, unknown>;

function asRecord(config: LayerConfig | null | undefined): ConfigRecord {
  return config && typeof config === 'object' && !Array.isArray(config)
    ? (config as ConfigRecord)
    : {};
}

function textOf(value: unknown): string {
  if (typeof value === 'string') return value;
  if (value === undefined || value === null) return '';
  return String(value);
}

function regexInvalid(pattern: string, jsEngine = true): boolean {
  // 先把后端宽松语法（(?i)/(?-i)/(?P<name>...)）转换为等价 JS 正则再校验，
  // 既避免误报，也避免宽松前缀掩盖其后的非法语法（如 `(?i)[`）。
  const translated = translateRustRegex(pattern, '');
  if (translated) {
    try {
      new RegExp(translated.source, translated.flags);
      return false;
    } catch {
      return true;
    }
  }
  // 后端 Rust 合法但 JS 无法等价表示的标志语法（x/U/u/R、作用域修饰符）：
  // 后端执行层保持宽松不误报；浏览器本地渲染层仍按 JS 严格校验。
  if (!jsEngine && isRustOnlyFlagSyntax(pattern)) return false;
  try {
    new RegExp(pattern);
    return false;
  } catch {
    return true;
  }
}

/** 供后端 Rust 正则执行的输入框复用与后端图层一致的宽松校验（JS 不支持的合法构造不误报）。 */
export function isBackendRegexInvalid(pattern: string): boolean {
  return regexInvalid(pattern, false);
}

function textMatchIssues(config: ConfigRecord, emptyMessage: string): string[] {
  const raw = config.query !== undefined ? config.query : config.pattern;
  const text = textOf(raw);
  if (text.trim() === '') return [emptyMessage];
  if (config.regex === true && regexInvalid(text)) return ['正则表达式无效'];
  return [];
}

function jsonFieldIssues(config: ConfigRecord, jsEngine = true): string[] {
  const issues: string[] = [];
  const field = typeof config.field === 'string' ? config.field.trim() : '';
  if (!field) issues.push('未填写字段路径');
  const operator =
    typeof config.operator === 'string' && config.operator ? config.operator : 'equals';
  if (!JSON_OPERATORS.has(operator)) {
    issues.push('未知运算符');
    return issues;
  }
  if (operator === 'exists') return issues;
  const rawValue = config.value;
  const value =
    rawValue === undefined || rawValue === null
      ? ''
      : typeof rawValue === 'string'
        ? rawValue
        : String(rawValue);
  if (value === '') {
    issues.push('未填写匹配值');
    return issues;
  }
  if (operator === 'regex' && regexInvalid(value, jsEngine)) {
    issues.push('正则表达式无效');
  } else if ((operator === 'gt' || operator === 'lt') && parseFiniteNumberText(value) === null) {
    issues.push('大于/小于需要有效数值');
  }
  return issues;
}

const ISO_BOUND_PATTERN =
  /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2}):(\d{2})(?:[.,](\d{1,6}))?(Z|[+-]\d{2}:?\d{2})?)?$/;

function isValidIsoBound(text: string): boolean {
  const match = ISO_BOUND_PATTERN.exec(text);
  if (!match) return false;
  const [, year, month, day, hour = '0', minute = '0', second = '0', fraction = '', zone] = match;
  const y = Number(year);
  const mo = Number(month);
  const d = Number(day);
  const h = Number(hour);
  const mi = Number(minute);
  const s = Number(second);
  if (mo < 1 || mo > 12 || d < 1 || d > 31) return false;
  if (h > 23 || mi > 59 || s > 59) return false;
  if (zone && zone !== 'Z') {
    const digits = zone.slice(1).replace(':', '');
    const zoneHour = Number(digits.slice(0, 2));
    const zoneMinute = Number(digits.slice(2, 4));
    if (zoneHour > 23 || zoneMinute > 59) return false;
  }
  const millis = Number((fraction + '000').slice(0, 3));
  const date = new Date(Date.UTC(y, mo - 1, d, h, mi, s, millis));
  return (
    date.getUTCFullYear() === y &&
    date.getUTCMonth() === mo - 1 &&
    date.getUTCDate() === d &&
    date.getUTCHours() === h &&
    date.getUTCMinutes() === mi &&
    date.getUTCSeconds() === s
  );
}

function isValidTimeBound(text: string): boolean {
  const trimmed = text.trim();
  if (!trimmed) return true;
  if (UNIX_BOUND_PATTERN.test(trimmed)) return true;
  if (isValidIsoBound(trimmed)) return true;
  if (/^\d{1,2}\/\d{1,2}\/\d{4}(?: \d{2}:\d{2}:\d{2})?$/.test(trimmed)) {
    const [datePart, timePart] = trimmed.split(' ');
    const [month, day, year] = datePart.split('/').map(Number);
    const [hour = 0, minute = 0, second = 0] = timePart ? timePart.split(':').map(Number) : [];
    if (month < 1 || month > 12 || day < 1 || day > 31 || hour > 23 || minute > 59 || second > 59) {
      return false;
    }
    const date = new Date(year, month - 1, day, hour, minute, second);
    return date.getFullYear() === year && date.getMonth() === month - 1 && date.getDate() === day;
  }
  return false;
}

function parseLineNumber(value: unknown, fallback: number): number | null {
  if (value === undefined || value === null || value === '') return fallback;
  const text = String(value).trim();
  if (!/^[+-]?\d+$/.test(text)) return null;
  const parsed = Number(text);
  return Number.isFinite(parsed) && parsed >= 1 ? parsed : null;
}

/**
 * 校验内置图层配置并返回可读提示列表。
 * 无问题/未知插件类型返回空数组；空配置按 schema 默认值安全处理。
 */
export function getLayerConfigIssues(
  type: LayerType | string,
  config?: LayerConfig | null,
): string[] {
  const cfg = asRecord(config);
  switch (type) {
    case LayerType.FILTER: {
      const query = textOf(cfg.query);
      if (query.trim() === '') return ['未填写搜索模式'];
      if (cfg.regex === true && regexInvalid(query, false)) return ['正则表达式无效'];
      return [];
    }
    case LayerType.TRANSFORM: {
      const find = textOf(cfg.find);
      if (find.trim() === '') return ['未填写查找内容'];
      if (cfg.regex === true && regexInvalid(find, false)) return ['正则表达式无效'];
      return [];
    }
    case LayerType.HIGHLIGHT:
    case LayerType.ROWTINT:
      return textMatchIssues(cfg, '未填写匹配内容');
    case LayerType.JSON_FIELD:
      return jsonFieldIssues(cfg, false);
    case LayerType.JSON_FIELD_HIGHLIGHT:
      return jsonFieldIssues(cfg, true);
    case LayerType.TIME_RANGE: {
      if (cfg.pattern === undefined) return [];
      const pattern = typeof cfg.pattern === 'string' ? cfg.pattern : '';
      if (pattern.trim() === '') return ['未填写时间正则'];
      if (regexInvalid(pattern, false)) return ['时间正则表达式无效'];
      if (cfg.format === undefined) return [];
      const format = textOf(cfg.format);
      if (format.trim() === '') return ['未填写时间格式'];
      if (invalidStrptimeFormat(format)) return ['时间格式无效'];
      return [];
    }
    case LayerType.TIME_RANGE_FILTER: {
      const issues: string[] = [];
      const start = typeof cfg.start_time === 'string' ? cfg.start_time : '';
      const end = typeof cfg.end_time === 'string' ? cfg.end_time : '';
      if (start.trim() && !isValidTimeBound(start)) issues.push('开始时间格式无效');
      if (end.trim() && !isValidTimeBound(end)) issues.push('结束时间格式无效');
      return issues;
    }
    case LayerType.RELATIVE_TIME_FILTER: {
      const issues: string[] = [];
      const rawValue = cfg.value === undefined || cfg.value === null ? '1' : String(cfg.value);
      const numeric = parseFiniteNumberText(rawValue);
      if (numeric === null || !(numeric > 0)) {
        issues.push('时间数值需为正数');
      }
      const unit = cfg.unit === undefined || cfg.unit === null ? 'hours' : String(cfg.unit);
      if (!RELATIVE_UNITS.has(unit)) issues.push('时间单位无效');
      const anchor = cfg.anchor === undefined || cfg.anchor === null ? 'now' : String(cfg.anchor);
      if (!RELATIVE_ANCHORS.has(anchor)) issues.push('时间基准无效');
      return issues;
    }
    case LayerType.RANGE: {
      const start = parseLineNumber(cfg.start, 1);
      const end = parseLineNumber(cfg.end, 100);
      if (start === null || end === null) return ['行号需为正整数'];
      if (start > end) return ['开始行号大于结束行号'];
      return [];
    }
    case LayerType.LEVEL:
      if (Array.isArray(cfg.levels) && cfg.levels.length === 0) {
        return ['未选择任何日志等级（会隐藏所有日志）'];
      }
      return [];
    default:
      return [];
  }
}
