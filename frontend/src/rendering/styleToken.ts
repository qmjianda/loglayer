/**
 * 引擎渲染段 `style_token` → 主题/行内样式映射（与主题无关的 token 只在此解码）。
 */
import { tintBackground } from './color';
import type { HighlightSegment } from './types';

export interface EngineStyledSegment {
  start: number;
  end: number;
  styleToken: string;
}

export interface EngineRowStyleTokens {
  backgroundToken?: string | null;
  colorToken?: string | null;
}

function parseHighlightToken(token: string): Omit<HighlightSegment, 'start' | 'end'> | null {
  const parts = token.split('|');
  if (parts[0] !== 'highlight' || parts.length < 4) return null;
  const color = parts[1];
  const opacityValue = Number(parts[2]);
  const opacity = Number.isFinite(opacityValue) ? Math.min(100, Math.max(0, opacityValue)) : 100;
  return { color, opacity, isSearch: parts[3] === '1' };
}

/** `rowtint|color|opacity` → 行背景 CSS；兼容非法 token 返回 undefined。 */
export function parseRowBackgroundToken(token: string | null | undefined): string | undefined {
  if (!token) return undefined;
  const parts = token.split('|');
  if (parts[0] !== 'rowtint' || parts.length < 3) return undefined;
  const color = parts[1];
  if (!color) return undefined;
  const opacity = Number(parts[2]);
  return tintBackground(color, Number.isFinite(opacity) ? opacity : 20);
}

/** 将 UTF-8 字节偏移转换为 JS 字符串 UTF-16 code unit 索引。 */
function buildByteToUnitMap(content: string): { bytes: number[]; units: number[] } {
  const bytes = [0];
  const units = [0];
  let byteTotal = 0;
  let unitTotal = 0;
  for (const ch of content) {
    const cp = ch.codePointAt(0) ?? 0;
    const byteLen = cp <= 0x7f ? 1 : cp <= 0x7ff ? 2 : cp <= 0xffff ? 3 : 4;
    byteTotal += byteLen;
    unitTotal += ch.length;
    bytes.push(byteTotal);
    units.push(unitTotal);
  }
  return { bytes, units };
}

function mapOffset(map: { bytes: number[]; units: number[] }, target: number): number {
  const { bytes, units } = map;
  if (target <= 0) return 0;
  if (target >= bytes[bytes.length - 1]) return units[units.length - 1];
  let lo = 0;
  let hi = bytes.length - 1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const value = bytes[mid];
    if (value === target) return units[mid];
    if (value < target) lo = mid + 1;
    else hi = mid - 1;
  }
  return units[Math.max(0, hi)];
}

/** 解码引擎段：字节范围转 UTF-16 索引并解析 style_token。 */
export function mapEngineSegments(
  content: string,
  segments: readonly EngineStyledSegment[],
): HighlightSegment[] {
  if (!segments || segments.length === 0) return [];
  const map = buildByteToUnitMap(content);
  const out: HighlightSegment[] = [];
  for (const segment of segments) {
    const style = parseHighlightToken(segment.styleToken);
    if (!style) continue;
    const start = mapOffset(map, segment.start);
    const end = mapOffset(map, segment.end);
    if (end > start) out.push({ start, end, ...style });
  }
  return out;
}
