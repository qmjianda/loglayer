/** 行窗口缓存合并与裁剪的纯函数。 */

export function mergeLineWindow<T>(
  prev: Map<number, T>,
  lines: readonly unknown[],
  start: number,
): Map<number, T> {
  const next = new Map(prev);
  lines.forEach((line, idx) => {
    if (line == null) return;
    next.set(start + idx, line as T);
  });
  return next;
}

export function applyLineWindow<T>(
  prev: Map<number, T>,
  lines: readonly unknown[],
  start: number,
  center: number,
  maxCached: number,
  clearDistance: number,
): Map<number, T> {
  const next = mergeLineWindow(prev, lines, start);
  if (next.size > maxCached) {
    for (const key of next.keys()) {
      if (Math.abs(Number(key) - center) > clearDistance) {
        next.delete(key);
      }
    }
  }
  return next;
}

export function isCompleteLineWindow(lines: readonly unknown[], expected: number): boolean {
  return lines.length === expected && !lines.some((line) => line == null);
}

export interface GapLineWindowResult<T> {
  rows: Map<number, T>;
  writtenKeys: number[];
  evictedKeys: number[];
}

/**
 * 缺口窗口合并：只写入本次请求区间 [start, end) 内缺失/旧版本可替换的非 null 行。
 *
 * - 同数据版本已有有效键（不在 staleKeys）保留原对象引用，不覆盖；
 * - stale 占位键可被新版本响应替换；null 不写入、保留原 stale/缺失状态；
 * - 无任何写入时返回原 Map 同一引用；有写入才复制并按既有规则裁剪；
 * - 请求区间外多余行忽略；裁剪返回 evictedKeys 供调用方同步清理 stale 元数据。
 */
export function applyGapLineWindow<T>(
  prev: Map<number, T>,
  lines: readonly unknown[],
  start: number,
  end: number,
  staleKeys: ReadonlySet<number>,
  center: number,
  maxCached: number,
  clearDistance: number,
): GapLineWindowResult<T> {
  if (end <= start || lines.length === 0) {
    return { rows: prev, writtenKeys: [], evictedKeys: [] };
  }
  let next: Map<number, T> | null = null;
  const writtenKeys: number[] = [];
  const limit = Math.min(lines.length, end - start);
  for (let idx = 0; idx < limit; idx++) {
    const line = lines[idx];
    if (line == null) continue;
    const key = start + idx;
    const replaceable = !prev.has(key) || staleKeys.has(key);
    if (!replaceable) continue;
    if (next === null) next = new Map(prev);
    next.set(key, line as T);
    writtenKeys.push(key);
  }
  if (next === null) {
    return { rows: prev, writtenKeys: [], evictedKeys: [] };
  }
  const evictedKeys: number[] = [];
  if (next.size > maxCached) {
    for (const key of next.keys()) {
      if (Math.abs(Number(key) - center) > clearDistance) {
        next.delete(key);
        evictedKeys.push(key);
      }
    }
  }
  return { rows: next, writtenKeys, evictedKeys };
}
