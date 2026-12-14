import { detectJson } from '../utils/jsonTree';
import type { HighlightSegment, RenderResult } from './types';

export const JSON_STRUCTURED_TYPE = 'JSON_STRUCTURED';
export const JSON_KEY_COLOR = '#3b82f6';
export const JSON_VALUE_COLOR = '#10b981';

const TOKEN_PATTERN =
  /"(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\btrue\b|\bfalse\b|\bnull\b/g;

interface JsonRenderConfig {
  keyColor?: unknown;
  valueColor?: unknown;
}

function resolveColors(rawConfig: unknown): { keyColor: string; valueColor: string } {
  const config =
    rawConfig && typeof rawConfig === 'object' && !Array.isArray(rawConfig)
      ? (rawConfig as JsonRenderConfig)
      : {};
  return {
    keyColor:
      typeof config.keyColor === 'string' && config.keyColor ? config.keyColor : JSON_KEY_COLOR,
    valueColor:
      typeof config.valueColor === 'string' && config.valueColor
        ? config.valueColor
        : JSON_VALUE_COLOR,
  };
}

function isKeyToken(content: string, tokenEnd: number): boolean {
  let cursor = tokenEnd;
  while (cursor < content.length && /\s/.test(content[cursor])) cursor += 1;
  return content[cursor] === ':';
}

/**
 * JSON Lines 结构化渲染：仅对单行 JSON 对象做 key/value 着色。
 * 非 JSON、数组、标量或非法行返回空结果，由调用方按原文本渲染。
 */
export function jsonStructuredRenderer(content: string, rawConfig: unknown): RenderResult {
  const parsed = detectJson(content);
  if (
    !parsed.valid ||
    !parsed.data ||
    typeof parsed.data !== 'object' ||
    Array.isArray(parsed.data)
  ) {
    return { segments: [] };
  }

  const { keyColor, valueColor } = resolveColors(rawConfig);
  const segments: HighlightSegment[] = [];
  for (const match of content.matchAll(TOKEN_PATTERN)) {
    const token = match[0];
    const start = match.index ?? 0;
    const end = start + token.length;
    const isString = token.startsWith('"');
    const color = isString && isKeyToken(content, end) ? keyColor : valueColor;
    segments.push({ start, end, color, opacity: 100, isSearch: false });
  }
  return { segments };
}
